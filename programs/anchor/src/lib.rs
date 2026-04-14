use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};
// Import Metaplex types for NFT Minting
use anchor_spl::metadata::{
    create_master_edition_v3, create_metadata_accounts_v3, 
    CreateMasterEditionV3, CreateMetadataAccountsV3, 
    Metadata,
};
use mpl_token_metadata::types::DataV2;

declare_id!("F1pN8uizaEUJhc6t5SGaoyVDz8Tf29t9Z37jQCdhe7Kd");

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

    /// Mints a formal Batch NFT (Toucan Style)
    pub fn mint_batch_nft(
        ctx: Context<MintBatchNFT>, 
        name: String, 
        symbol: String, 
        uri: String
    ) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        registry.batch_counter += 1;
        let token_id = registry.batch_counter;

        // 1. Create Metadata Account for the NFT
        let cpi_context = CpiContext::new(
            ctx.accounts.token_metadata_program.to_account_info(),
            CreateMetadataAccountsV3 {
                metadata: ctx.accounts.metadata.to_account_info(),
                mint: ctx.accounts.nft_mint.to_account_info(),
                mint_authority: ctx.accounts.user.to_account_info(),
                payer: ctx.accounts.user.to_account_info(),
                update_authority: ctx.accounts.user.to_account_info(),
                system_program: ctx.accounts.system_program.to_account_info(),
                rent: ctx.accounts.rent.to_account_info(),
            },
        );

        let data_v2 = DataV2 {
            name: name,
            symbol: symbol,
            uri: uri.clone(),
            seller_fee_basis_points: 0,
            creators: None,
            collection: None,
            uses: None,
        };

        create_metadata_accounts_v3(cpi_context, data_v2, false, true, None)?;

        // 2. Mint 1 token to the user's associated token account
        let mint_context = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            anchor_spl::token::MintTo {
                mint: ctx.accounts.nft_mint.to_account_info(),
                to: ctx.accounts.nft_token_account.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        );
        anchor_spl::token::mint_to(mint_context, 1)?;

        // 3. Create Master Edition (Makes it a unique 1/1 NFT)
        let edition_context = CpiContext::new(
            ctx.accounts.token_metadata_program.to_account_info(),
            CreateMasterEditionV3 {
                edition: ctx.accounts.master_edition.to_account_info(),
                metadata: ctx.accounts.metadata.to_account_info(),
                mint: ctx.accounts.nft_mint.to_account_info(),
                mint_authority: ctx.accounts.user.to_account_info(),
                payer: ctx.accounts.user.to_account_info(),
                update_authority: ctx.accounts.user.to_account_info(),
                system_program: ctx.accounts.system_program.to_account_info(),
                token_program: ctx.accounts.token_program.to_account_info(),
                rent: ctx.accounts.rent.to_account_info(),
            },
        );

        create_master_edition_v3(edition_context, Some(0))?;

        // 3. Save internal tracking data
        let batch = &mut ctx.accounts.batch_data;
        batch.nft_mint = ctx.accounts.nft_mint.key();
        batch.owner = ctx.accounts.user.key();
        batch.status = BatchStatus::Pending;
        batch.uri = uri;
        batch.token_id = token_id;

        Ok(())
    }

    // ... (update_batch_with_data and confirm_batch remain similar, 
    // ensuring they check batch_data.status)
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = 8 + Registry::SIZE,
        seeds = [b"registry"],
        bump
    )]
    pub registry: Account<'info, Registry>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct MintBatchNFT<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        init,
        payer = user,
        mint::decimals = 0,
        mint::authority = user,
        mint::freeze_authority = user,
    )]
    pub nft_mint: Account<'info, Mint>,

    #[account(
        init,
        payer = user,
        associated_token::mint = nft_mint,
        associated_token::authority = user,
    )]
    pub nft_token_account: Account<'info, TokenAccount>,

    /// Metaplex Metadata Account
    /// CHECK: Validated by Metadata Program
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,

    /// Metaplex Master Edition Account
    /// CHECK: Validated by Metadata Program
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,

    #[account(
        init,
        payer = user,
        space = 8 + Batch::SIZE,
        seeds = [b"batch", nft_mint.key().as_ref()],
        bump
    )]
    pub batch_data: Account<'info, Batch>,

    #[account(mut, seeds = [b"registry"], bump = registry.bump)]
    pub registry: Account<'info, Registry>,

    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, anchor_spl::associated_token::AssociatedToken>,
    pub token_metadata_program: Program<'info, Metadata>,
    pub rent: Sysvar<'info, Rent>,
}

#[account]
pub struct Batch {
    pub nft_mint: Pubkey,   // Link to the NFT
    pub token_id: u64,
    pub owner: Pubkey,
    pub status: BatchStatus,
    pub quantity: u64,
    pub serial_number: String,
    pub project_vintage_id: u64,
    pub uri: String,
}

impl Batch {
    pub const SIZE: usize = 32 + 8 + 32 + 1 + 8 + 200 + 8 + 200;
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

#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq)]
pub enum BatchStatus {
    Pending,
    Confirmed,
    Fractionalized,
}