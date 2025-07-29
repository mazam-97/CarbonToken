use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount, Mint, MintTo, mint_to};

declare_id!("45bjXiYn5Y5LF67KN5NzM23Aw6UPNfvV1cu6fEMY4bd1");

#[program]
pub mod carbon_credit_tokenizer {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>) -> Result<()> { 
        let pda = &mut ctx.accounts.registry;
        pda.authority = ctx.accounts.authority.key();
        pda.batch_counter = 0;
        pda.bump = ctx.bumps.registry;
        Ok(())
    }

    pub fn mint_empty_batch(ctx: Context<MintEmptyBatch>, next_id: u64) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        let batch = &mut ctx.accounts.batch;
        registry.batch_counter = next_id;
        batch.token_id = next_id;
        batch.owner = ctx.accounts.user.key();
        batch.status = BatchStatus::Pending;
        batch.quantity = 0;
        batch.serial_number = String::new();
        batch.project_vintage_id = 0;
        batch.uri = String::new();
        batch.bump = ctx.bumps.batch;
        emit!(BatchMinted {
            token_id: batch.token_id,
            owner: batch.owner,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    pub fn update_batch_with_data(
        ctx: Context<UpdateBatchWithData>,
        serial_number: String,
        quantity: u64,
        uri: String,
    ) -> Result<()> {
        let batch = &mut ctx.accounts.batch;
        require!(
            batch.status == BatchStatus::Pending,
            CarbonCreditError::InvalidStatus
        );
        require!(
            ctx.accounts.verifier.key() == ctx.accounts.registry.authority ||
            ctx.accounts.verifier.key() == batch.owner,
            CarbonCreditError::Unauthorized
        );
        require!(quantity > 0, CarbonCreditError::InvalidQuantity);
        batch.serial_number = serial_number.clone();
        batch.quantity = quantity;
        batch.uri = uri;
        emit!(BatchUpdated {
            token_id: batch.token_id,
            serial_number,
            quantity,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    pub fn link_with_vintage(
        ctx: Context<LinkWithVintage>,
        project_vintage_id: u64,
    ) -> Result<()> {
        let batch = &mut ctx.accounts.batch;
        require!(
            ctx.accounts.verifier.key() == ctx.accounts.registry.authority,
            CarbonCreditError::Unauthorized
        );
        require!(
            batch.status == BatchStatus::Pending,
            CarbonCreditError::InvalidStatus
        );
        batch.project_vintage_id = project_vintage_id;
        emit!(BatchLinkedWithVintage {
            token_id: batch.token_id,
            project_vintage_id,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    pub fn confirm_batch(ctx: Context<ConfirmBatch>) -> Result<()> {
        let batch = &mut ctx.accounts.batch;
        require!(
            ctx.accounts.verifier.key() == ctx.accounts.registry.authority,
            CarbonCreditError::Unauthorized
        );
        require!(
            batch.status == BatchStatus::Pending,
            CarbonCreditError::InvalidStatus
        );
        require!(
            batch.project_vintage_id > 0,
            CarbonCreditError::MissingVintage
        );
        require!(
            !batch.serial_number.is_empty(),
            CarbonCreditError::MissingSerialNumber
        );
        batch.status = BatchStatus::Confirmed;
        emit!(BatchConfirmed {
            token_id: batch.token_id,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    pub fn reject_batch(
        ctx: Context<RejectBatch>,
        comment: String,
    ) -> Result<()> {
        let batch = &mut ctx.accounts.batch;
        require!(
            ctx.accounts.verifier.key() == ctx.accounts.registry.authority,
            CarbonCreditError::Unauthorized
        );
        require!(
            batch.status == BatchStatus::Pending,
            CarbonCreditError::InvalidStatus
        );
        batch.status = BatchStatus::Rejected;
        emit!(BatchRejected {
            token_id: batch.token_id,
            comment,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    pub fn fractionalize_batch(ctx: Context<FractionalizeBatch>) -> Result<()> {
        let batch = &mut ctx.accounts.batch;
        require!(
            ctx.accounts.owner.key() == batch.owner,
            CarbonCreditError::Unauthorized
        );
        require!(
            batch.status == BatchStatus::Confirmed,
            CarbonCreditError::InvalidStatus
        );
        // Mint tokens equal to the quantity
        let registry = &ctx.accounts.registry;
        let seeds = &[b"registry" as &[u8], &[registry.bump]];
        let signer = &[&seeds[..]];
        let cpi_accounts = MintTo {
            mint: ctx.accounts.token_mint.to_account_info(),
            to: ctx.accounts.token_account.to_account_info(),
            authority: ctx.accounts.registry.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer);
        mint_to(cpi_ctx, batch.quantity)?;
        batch.status = BatchStatus::Fractionalized;
        emit!(BatchFractionalized {
            token_id: batch.token_id,
            owner: batch.owner,
            quantity: batch.quantity,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(
        init,
        payer = authority,
        space = 8 + Registry::SIZE,
        seeds = [b"registry"],
        bump
    )]
    pub registry: Account<'info, Registry>,
    #[account(mut)]
    pub authority: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(next_id: u64)]
pub struct MintEmptyBatch<'info> {
    #[account(
        mut,
        seeds = [b"registry"],
        bump = registry.bump
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        init,
        payer = user,
        space = 8 + Batch::SIZE,
        seeds = [b"batch", next_id.to_le_bytes().as_ref()],
        bump
    )]
    pub batch: Account<'info, Batch>,
    #[account(mut)]
    pub user: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UpdateBatchWithData<'info> {
    #[account(
        seeds = [b"registry"],
        bump = registry.bump
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        mut,
        seeds = [b"batch", &batch.token_id.to_le_bytes()],
        bump = batch.bump
    )]
    pub batch: Account<'info, Batch>,
    pub verifier: Signer<'info>,
}

#[derive(Accounts)]
pub struct LinkWithVintage<'info> {
    #[account(
        seeds = [b"registry"],
        bump = registry.bump
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        mut,
        seeds = [b"batch", &batch.token_id.to_le_bytes()],
        bump = batch.bump
    )]
    pub batch: Account<'info, Batch>,
    pub verifier: Signer<'info>,
}

#[derive(Accounts)]
pub struct ConfirmBatch<'info> {
    #[account(
        seeds = [b"registry"],
        bump = registry.bump
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        mut,
        seeds = [b"batch", &batch.token_id.to_le_bytes()],
        bump = batch.bump
    )]
    pub batch: Account<'info, Batch>,
    pub verifier: Signer<'info>,
}

#[derive(Accounts)]
pub struct RejectBatch<'info> {
    #[account(
        seeds = [b"registry"],
        bump = registry.bump
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        mut,
        seeds = [b"batch", &batch.token_id.to_le_bytes()],
        bump = batch.bump
    )]
    pub batch: Account<'info, Batch>,
    pub verifier: Signer<'info>,
}

#[derive(Accounts)]
pub struct FractionalizeBatch<'info> {
    #[account(
        seeds = [b"registry"],
        bump = registry.bump
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        mut,
        seeds = [b"batch", &batch.token_id.to_le_bytes()],
        bump = batch.bump
    )]
    pub batch: Account<'info, Batch>,
    #[account(mut)]
    pub token_mint: Account<'info, Mint>,
    #[account(mut)]
    pub token_account: Account<'info, TokenAccount>,
    pub owner: Signer<'info>,
    pub token_program: Program<'info, Token>,
}

#[account]
pub struct Registry {
    pub authority: Pubkey,
    pub batch_counter: u64,
    pub bump: u8,
}

impl Registry {
    pub const SIZE: usize = 32 + 8 + 1;
}

#[account]
pub struct Batch {
    pub token_id: u64,
    pub owner: Pubkey,
    pub status: BatchStatus,
    pub quantity: u64,
    pub serial_number: String,
    pub project_vintage_id: u64,
    pub uri: String,
    pub bump: u8,
}

impl Batch {
    pub const SIZE: usize = 8 + 32 + 1 + 8 + 200 + 8 + 200 + 1;
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq)]
pub enum BatchStatus {
    Pending,
    Confirmed,
    Rejected,
    Fractionalized,
}

#[event]
pub struct BatchMinted {
    pub token_id: u64,
    pub owner: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct BatchUpdated {
    pub token_id: u64,
    pub serial_number: String,
    pub quantity: u64,
    pub timestamp: i64,
}

#[event]
pub struct BatchLinkedWithVintage {
    pub token_id: u64,
    pub project_vintage_id: u64,
    pub timestamp: i64,
}

#[event]
pub struct BatchConfirmed {
    pub token_id: u64,
    pub timestamp: i64,
}

#[event]
pub struct BatchRejected {
    pub token_id: u64,
    pub comment: String,
    pub timestamp: i64,
}

#[event]
pub struct BatchFractionalized {
    pub token_id: u64,
    pub owner: Pubkey,
    pub quantity: u64,
    pub timestamp: i64,
}

#[error_code]
pub enum CarbonCreditError {
    #[msg("Invalid status for this operation")]
    InvalidStatus,
    #[msg("Unauthorized to perform this action")]
    Unauthorized,
    #[msg("Invalid quantity")]
    InvalidQuantity,
    #[msg("Missing vintage information")]
    MissingVintage,
    #[msg("Missing serial number")]
    MissingSerialNumber,
}