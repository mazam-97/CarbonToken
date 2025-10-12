use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{mint_to, Mint, MintTo, Token, TokenAccount, transfer, Transfer},
};

declare_id!("7TFyk5WD1TtZ8UPcWS5YvPzyqaWPgUeq5vtYM6mMq19o");

/// Carbon Credit MVP Program
/// 
/// Demonstrates the core anti-double-spending mechanisms from Toucan Protocol:
/// 1. Serial number uniqueness enforcement
/// 2. Batch status lifecycle control  
/// 3. Role-based access control
/// 4. NFT to fungible token conversion tracking
/// 
/// 
#[program]
pub mod carbon_credit_mvp {
    use super::*;

    /// Initialize the carbon credit registry
    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        registry.authority = ctx.accounts.authority.key();
        registry.verifier = ctx.accounts.authority.key(); // Initially authority is verifier
        registry.batch_counter = 0;
        registry.paused = false;
        registry.bump = ctx.bumps.registry;
        
        msg!("Carbon Credit Registry initialized");
        Ok(())
    }

    /// Mint empty batch NFT - entry point for carbon bridging
    pub fn mint_empty_batch(ctx: Context<MintEmptyBatch>) -> Result<()> {
        require!(!ctx.accounts.registry.paused, CarbonError::ContractPaused);
        
        let registry = &mut ctx.accounts.registry;
        let batch = &mut ctx.accounts.batch;
        
        // Increment counter
        registry.batch_counter += 1;
        let token_id = registry.batch_counter;
        
        // Mint the NFT (1 token with 0 decimals)
        let bump_bytes = [registry.bump];
        let seeds = &[b"registry", bump_bytes.as_ref()];
        let signer = &[&seeds[..]];
        
        mint_to(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                MintTo {
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.token_account.to_account_info(),
                    authority: ctx.accounts.registry.to_account_info(),
                },
                signer,
            ),
            1, // Mint exactly 1 NFT
        )?;

        // Initialize batch data
        batch.token_id = token_id;
        batch.owner = ctx.accounts.user.key();
        batch.mint = ctx.accounts.mint.key();
        batch.status = BatchStatus::Pending;
        batch.serial_number = String::new();
        batch.quantity = 0;
        batch.project_vintage_id = 0;
        batch.bump = ctx.bumps.batch;
        
        emit!(BatchMinted {
            token_id,
            owner: batch.owner,
            timestamp: Clock::get()?.unix_timestamp,
        });
        
        msg!("Empty batch NFT minted with ID: {}", token_id);
        Ok(())
    }

    /// Update batch with carbon credit data
    pub fn update_batch_data(
        ctx: Context<UpdateBatchData>,
        serial_number: String,
        quantity: u64,
        project_vintage_id: u64,
    ) -> Result<()> {
        require!(!ctx.accounts.registry.paused, CarbonError::ContractPaused);
        
        let batch = &mut ctx.accounts.batch;
        let verifier = ctx.accounts.verifier.key();
        let registry = &ctx.accounts.registry;
        
        // Authorization check - only verifier or batch owner
        require!(
            verifier == registry.verifier || verifier == batch.owner,
            CarbonError::Unauthorized
        );
        
        require!(batch.status == BatchStatus::Pending, CarbonError::InvalidStatus);
        require!(quantity > 0, CarbonError::InvalidQuantity);
        require!(!serial_number.is_empty(), CarbonError::MissingSerialNumber);
        
        batch.serial_number = serial_number.clone();
        batch.quantity = quantity;
        batch.project_vintage_id = project_vintage_id;
        
        emit!(BatchUpdated {
            token_id: batch.token_id,
            serial_number: serial_number.clone(),
            quantity,
            timestamp: Clock::get()?.unix_timestamp,
        });
        
        msg!("Batch {} updated with serial: {}, quantity: {}", 
             batch.token_id, serial_number, quantity);
        Ok(())
    }

    /// Confirm batch after verification (anti-double-spending check)
    pub fn confirm_batch(ctx: Context<ConfirmBatch>) -> Result<()> {
        require!(!ctx.accounts.registry.paused, CarbonError::ContractPaused);
        
        let batch = &mut ctx.accounts.batch;
        let registry = &mut ctx.accounts.registry;
        let serial_tracker = &mut ctx.accounts.serial_tracker;
        
        // Only verifier can confirm
        require!(
            ctx.accounts.verifier.key() == registry.verifier,
            CarbonError::Unauthorized
        );
        
        require!(batch.status == BatchStatus::Pending, CarbonError::InvalidStatus);
        require!(!batch.serial_number.is_empty(), CarbonError::MissingSerialNumber);
        require!(batch.project_vintage_id > 0, CarbonError::MissingVintage);
        
        // CRITICAL: Anti-double-spending check
        require!(!serial_tracker.is_used, CarbonError::SerialNumberAlreadyUsed);
        
        // Mark serial number as used (prevents double spending)
        serial_tracker.is_used = true;
        serial_tracker.batch_token_id = batch.token_id;
        serial_tracker.confirmed_at = Clock::get()?.unix_timestamp;
        
        // Update batch status
        batch.status = BatchStatus::Confirmed;
        
        emit!(BatchConfirmed {
            token_id: batch.token_id,
            serial_number: batch.serial_number.clone(),
            timestamp: Clock::get()?.unix_timestamp,
        });
        
        msg!("Batch {} confirmed with serial: {}", batch.token_id, batch.serial_number);
        Ok(())
    }

    /// Reject batch with comment
    pub fn reject_batch(
        ctx: Context<RejectBatch>,
        comment: String,
    ) -> Result<()> {
        require!(!ctx.accounts.registry.paused, CarbonError::ContractPaused);
        
        let batch = &mut ctx.accounts.batch;
        let registry = &ctx.accounts.registry;
        
        require!(
            ctx.accounts.verifier.key() == registry.verifier,
            CarbonError::Unauthorized
        );
        require!(batch.status == BatchStatus::Pending, CarbonError::InvalidStatus);
        
        batch.status = BatchStatus::Rejected;
        
        emit!(BatchRejected {
            token_id: batch.token_id,
            comment: comment.clone(),
            timestamp: Clock::get()?.unix_timestamp,
        });
        
        msg!("Batch {} rejected: {}", batch.token_id, comment);
        Ok(())
    }

    /// Fractionalize confirmed batch into fungible tokens
    pub fn fractionalize_batch(ctx: Context<FractionalizeBatch>) -> Result<()> {
        require!(!ctx.accounts.registry.paused, CarbonError::ContractPaused);
        
        let batch = &mut ctx.accounts.batch;
        
        require!(
            ctx.accounts.owner.key() == batch.owner,
            CarbonError::Unauthorized
        );
        require!(batch.status == BatchStatus::Confirmed, CarbonError::InvalidStatus);
        
        // Transfer NFT to escrow (locks the original NFT)
        transfer(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.nft_token_account.to_account_info(),
                    to: ctx.accounts.escrow_nft_account.to_account_info(),
                    authority: ctx.accounts.owner.to_account_info(),
                },
            ),
            1,
        )?;
        
        // Mint fungible carbon tokens equal to batch quantity
        let registry = &ctx.accounts.registry;
        let bump_bytes = [registry.bump];
        let seeds = &[b"registry", bump_bytes.as_ref()];
        let signer = &[&seeds[..]];
        
        mint_to(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                MintTo {
                    mint: ctx.accounts.carbon_token_mint.to_account_info(),
                    to: ctx.accounts.carbon_token_account.to_account_info(),
                    authority: ctx.accounts.registry.to_account_info(),
                },
                signer,
            ),
            batch.quantity,
        )?;
        
        batch.status = BatchStatus::Fractionalized;
        
        emit!(BatchFractionalized {
            token_id: batch.token_id,
            owner: batch.owner,
            quantity: batch.quantity,
            timestamp: Clock::get()?.unix_timestamp,
        });
        
        msg!("Batch {} fractionalized into {} tokens", batch.token_id, batch.quantity);
        Ok(())
    }

    /// Check if serial number is already used (public query)
    pub fn check_serial_number(ctx: Context<CheckSerialNumber>, _serial_number: String) -> Result<bool> {
        Ok(ctx.accounts.serial_tracker.is_used)
    }

    /// Admin: Set verifier role
    pub fn set_verifier(ctx: Context<SetVerifier>, new_verifier: Pubkey) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        require!(
            ctx.accounts.authority.key() == registry.authority,
            CarbonError::Unauthorized
        );
        
        registry.verifier = new_verifier;
        msg!("Verifier updated to: {}", new_verifier);
        Ok(())
    }

    /// Admin: Pause contract
    pub fn pause(ctx: Context<AdminAction>) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        require!(
            ctx.accounts.authority.key() == registry.authority,
            CarbonError::Unauthorized
        );
        
        registry.paused = true;
        msg!("Contract paused");
        Ok(())
    }

    /// Admin: Unpause contract
    pub fn unpause(ctx: Context<AdminAction>) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        require!(
            ctx.accounts.authority.key() == registry.authority,
            CarbonError::Unauthorized
        );
        
        registry.paused = false;
        msg!("Contract unpaused");
        Ok(())
    }
}

// Account Structures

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
        seeds = [b"batch", (registry.batch_counter + 1).to_le_bytes().as_ref()],
        bump
    )]
    pub batch: Account<'info, Batch>,
    
    #[account(
        init,
        seeds = [b"batch_mint", (registry.batch_counter + 1).to_le_bytes().as_ref()],
        bump,
        payer = user,
        mint::decimals = 0,
        mint::authority = registry,
    )]
    pub mint: Account<'info, Mint>,
    
    #[account(
        init_if_needed,
        payer = user,
        associated_token::mint = mint,
        associated_token::authority = user,
    )]
    pub token_account: Account<'info, TokenAccount>,
    
    #[account(mut)]
    pub user: Signer<'info>,
    
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct UpdateBatchData<'info> {
    #[account(seeds = [b"registry"], bump = registry.bump)]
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
        mut,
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
    
    // Serial number tracker to prevent double spending
    #[account(
        init_if_needed,
        payer = verifier,
        space = 8 + SerialNumberTracker::SIZE,
        seeds = [b"serial", batch.serial_number.as_bytes()],
        bump
    )]
    pub serial_tracker: Account<'info, SerialNumberTracker>,
    
    #[account(mut)]
    pub verifier: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RejectBatch<'info> {
    #[account(seeds = [b"registry"], bump = registry.bump)]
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
    #[account(seeds = [b"registry"], bump = registry.bump)]
    pub registry: Account<'info, Registry>,
    
    #[account(
        mut,
        seeds = [b"batch", &batch.token_id.to_le_bytes()],
        bump = batch.bump
    )]
    pub batch: Account<'info, Batch>,
    
    // User's NFT token account
    #[account(mut)]
    pub nft_token_account: Account<'info, TokenAccount>,
    
    // NFT mint account
    pub nft_mint: Account<'info, Mint>,
    
    // Escrow account to hold the NFT
    #[account(
        init_if_needed,
        payer = owner,
        associated_token::mint = nft_mint,
        associated_token::authority = registry,
    )]
    pub escrow_nft_account: Account<'info, TokenAccount>,
    
    // Fungible carbon token mint
    #[account(
        init_if_needed,
        payer = owner,
        mint::decimals = 6,
        mint::authority = registry,
        seeds = [b"carbon_token", batch.project_vintage_id.to_le_bytes().as_ref()],
        bump
    )]
    pub carbon_token_mint: Account<'info, Mint>,
    
    // User's carbon token account
    #[account(
        init_if_needed,
        payer = owner,
        associated_token::mint = carbon_token_mint,
        associated_token::authority = owner,
    )]
    pub carbon_token_account: Account<'info, TokenAccount>,
    
    #[account(mut)]
    pub owner: Signer<'info>,
    
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
#[instruction(serial_number: String)]
pub struct CheckSerialNumber<'info> {
    #[account(
        seeds = [b"serial", serial_number.as_bytes()],
        bump
    )]
    pub serial_tracker: Account<'info, SerialNumberTracker>,
}

#[derive(Accounts)]
pub struct SetVerifier<'info> {
    #[account(
        mut,
        seeds = [b"registry"],
        bump = registry.bump
    )]
    pub registry: Account<'info, Registry>,
    pub authority: Signer<'info>,
}

#[derive(Accounts)]
pub struct AdminAction<'info> {
    #[account(
        mut,
        seeds = [b"registry"],
        bump = registry.bump
    )]
    pub registry: Account<'info, Registry>,
    pub authority: Signer<'info>,
}

// Data Structures

#[account]
pub struct Registry {
    pub authority: Pubkey,      // 32
    pub verifier: Pubkey,       // 32
    pub batch_counter: u64,     // 8
    pub paused: bool,           // 1
    pub bump: u8,               // 1
}

impl Registry {
    pub const SIZE: usize = 32 + 32 + 8 + 1 + 1;
}

#[account]
pub struct Batch {
    pub token_id: u64,              // 8
    pub owner: Pubkey,              // 32
    pub mint: Pubkey,               // 32
    pub status: BatchStatus,        // 1
    pub serial_number: String,      // 4 + 64
    pub quantity: u64,              // 8
    pub project_vintage_id: u64,    // 8
    pub bump: u8,                   // 1
}

impl Batch {
    pub const SIZE: usize = 8 + 32 + 32 + 1 + 68 + 8 + 8 + 1;
}

/// Critical for anti-double-spending: tracks used serial numbers
#[account]
pub struct SerialNumberTracker {
    pub is_used: bool,              // 1
    pub batch_token_id: u64,        // 8
    pub confirmed_at: i64,          // 8
}

impl SerialNumberTracker {
    pub const SIZE: usize = 1 + 8 + 8;
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq)]
pub enum BatchStatus {
    Pending,
    Confirmed,
    Rejected,
    Fractionalized,
}

// Events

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
pub struct BatchConfirmed {
    pub token_id: u64,
    pub serial_number: String,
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

// Error Codes

#[error_code]
pub enum CarbonError {
    #[msg("Contract is paused")]
    ContractPaused,
    #[msg("Unauthorized")]
    Unauthorized,
    #[msg("Invalid status")]
    InvalidStatus,
    #[msg("Invalid quantity")]
    InvalidQuantity,
    #[msg("Missing serial number")]
    MissingSerialNumber,
    #[msg("Missing vintage")]
    MissingVintage,
    #[msg("Serial number already used - prevents double spending")]
    SerialNumberAlreadyUsed,
}