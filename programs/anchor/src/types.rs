use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount, Mint};
// ============================================================================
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