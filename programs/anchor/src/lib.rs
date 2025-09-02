// Import necessary Anchor framework components for program development
use anchor_lang::prelude::*;
// Import SPL Token program components for token operations
use anchor_spl::token::{Token, TokenAccount, Mint, MintTo, mint_to};

// Program ID - unique identifier for this Solana program
declare_id!("EtV14c4BbNT9Za2LYyzX6kcGFFYcfXtpUF83UZrEDpq1");

/**
 * Carbon Credit Tokenizer Program
 * 
 * This program enables the tokenization of carbon credits on the Solana blockchain.
 * It provides a complete lifecycle management system for carbon credit batches,
 * from initial creation to fractionalization into fungible tokens.
 * 
 * Key Features:
 * - Registry management for centralized authority control
 * - Batch creation and lifecycle management
 * - Verification and approval workflow
 * - Fractionalization of confirmed batches into tradeable tokens
 */
#[program]
pub mod carbon_credit_tokenizer {
    use super::*;

    /**
     * Initialize the carbon credit registry
     * 
     * Creates a new registry account that serves as the central authority
     * for managing carbon credit batches. The registry tracks batch counters
     * and maintains the authority's public key.
     * 
     * @param ctx - Initialize context containing registry and authority accounts
     * @return Result<()> - Success or error status
     */
    pub fn initialize(ctx: Context<Initialize>) -> Result<()> { 
        let pda = &mut ctx.accounts.registry;
        pda.authority = ctx.accounts.authority.key();
        pda.batch_counter = 0;
        pda.bump = ctx.bumps.registry;
        Ok(())
    }

    /**
     * Mint an empty carbon credit batch
     * 
     * Creates a new batch with the specified ID in a pending state.
     * This is the first step in the carbon credit lifecycle, creating
     * an empty placeholder that will later be populated with data.
     * 
     * @param ctx - MintEmptyBatch context containing registry, batch, and user accounts
     * @param next_id - Unique identifier for the new batch
     * @return Result<()> - Success or error status
     * 
     * Emits: BatchMinted event with token ID, owner, and timestamp
     */
    pub fn mint_empty_batch(ctx: Context<MintEmptyBatch>, next_id: u64) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        let batch = &mut ctx.accounts.batch;
        
        // Update registry counter to track the latest batch ID
        registry.batch_counter = next_id;
        
        // Initialize batch with default values in pending state
        batch.token_id = next_id;
        batch.owner = ctx.accounts.user.key();
        batch.status = BatchStatus::Pending;
        batch.quantity = 0;
        batch.serial_number = String::new();
        batch.project_vintage_id = 0;
        batch.uri = String::new();
        batch.bump = ctx.bumps.batch;
        
        // Emit event to notify external systems of batch creation
        emit!(BatchMinted {
            token_id: batch.token_id,
            owner: batch.owner,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    /**
     * Update batch with carbon credit data
     * 
     * Populates a pending batch with actual carbon credit information
     * including serial number, quantity, and metadata URI. Only the
     * registry authority or batch owner can perform this operation.
     * 
     * @param ctx - UpdateBatchWithData context
     * @param serial_number - Unique serial number for the carbon credit
     * @param quantity - Amount of carbon credits in the batch
     * @param uri - URI pointing to metadata (JSON) for the batch
     * @return Result<()> - Success or error status
     * 
     * Requirements:
     * - Batch must be in Pending status
     * - Caller must be registry authority or batch owner
     * - Quantity must be greater than 0
     * 
     * Emits: BatchUpdated event with batch details and timestamp
     */
    pub fn update_batch_with_data(
        ctx: Context<UpdateBatchWithData>,
        serial_number: String,
        quantity: u64,
        uri: String,
    ) -> Result<()> {
        let batch = &mut ctx.accounts.batch;
        
        // Ensure batch is in the correct state for updates
        require!(
            batch.status == BatchStatus::Pending,
            CarbonCreditError::InvalidStatus
        );
        
        // Verify authorization - only authority or owner can update
        require!(
            ctx.accounts.verifier.key() == ctx.accounts.registry.authority ||
            ctx.accounts.verifier.key() == batch.owner,
            CarbonCreditError::Unauthorized
        );
        
        // Validate quantity is positive
        require!(quantity > 0, CarbonCreditError::InvalidQuantity);
        
        // Update batch with provided data
        batch.serial_number = serial_number.clone();
        batch.quantity = quantity;
        batch.uri = uri;
        
        // Emit update event for external tracking
        emit!(BatchUpdated {
            token_id: batch.token_id,
            serial_number,
            quantity,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    /**
     * Link batch with project vintage
     * 
     * Associates a carbon credit batch with a specific project vintage ID.
     * This creates traceability to the original carbon offset project and
     * vintage year. Only the registry authority can perform this operation.
     * 
     * @param ctx - LinkWithVintage context
     * @param project_vintage_id - ID linking to the project vintage
     * @return Result<()> - Success or error status
     * 
     * Requirements:
     * - Only registry authority can link vintages
     * - Batch must be in Pending status
     * 
     * Emits: BatchLinkedWithVintage event
     */
    pub fn link_with_vintage(
        ctx: Context<LinkWithVintage>,
        project_vintage_id: u64,
    ) -> Result<()> {
        let batch = &mut ctx.accounts.batch;
        
        // Only registry authority can link vintages
        require!(
            ctx.accounts.verifier.key() == ctx.accounts.registry.authority,
            CarbonCreditError::Unauthorized
        );
        
        // Batch must be pending to link vintage
        require!(
            batch.status == BatchStatus::Pending,
            CarbonCreditError::InvalidStatus
        );
        
        // Set the project vintage ID
        batch.project_vintage_id = project_vintage_id;
        
        // Emit linking event
        emit!(BatchLinkedWithVintage {
            token_id: batch.token_id,
            project_vintage_id,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    /**
     * Confirm a carbon credit batch
     * 
     * Moves a batch from Pending to Confirmed status after validation.
     * This is the final approval step before a batch can be fractionalized
     * into tradeable tokens. Only the registry authority can confirm batches.
     * 
     * @param ctx - ConfirmBatch context
     * @return Result<()> - Success or error status
     * 
     * Requirements:
     * - Only registry authority can confirm batches
     * - Batch must be in Pending status
     * - Batch must have a linked project vintage
     * - Batch must have a serial number
     * 
     * Emits: BatchConfirmed event
     */
    pub fn confirm_batch(ctx: Context<ConfirmBatch>) -> Result<()> {
        let batch = &mut ctx.accounts.batch;
        
        // Only registry authority can confirm
        require!(
            ctx.accounts.verifier.key() == ctx.accounts.registry.authority,
            CarbonCreditError::Unauthorized
        );
        
        // Batch must be pending
        require!(
            batch.status == BatchStatus::Pending,
            CarbonCreditError::InvalidStatus
        );
        
        // Validate all required data is present
        require!(
            batch.project_vintage_id > 0,
            CarbonCreditError::MissingVintage
        );
        require!(
            !batch.serial_number.is_empty(),
            CarbonCreditError::MissingSerialNumber
        );
        
        // Update status to confirmed
        batch.status = BatchStatus::Confirmed;
        
        // Emit confirmation event
        emit!(BatchConfirmed {
            token_id: batch.token_id,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    /**
     * Reject a carbon credit batch
     * 
     * Moves a batch from Pending to Rejected status with an optional comment
     * explaining the rejection reason. Only the registry authority can reject batches.
     * Rejected batches cannot be confirmed or fractionalized.
     * 
     * @param ctx - RejectBatch context
     * @param comment - Reason for rejection (stored on-chain)
     * @return Result<()> - Success or error status
     * 
     * Requirements:
     * - Only registry authority can reject batches
     * - Batch must be in Pending status
     * 
     * Emits: BatchRejected event with comment and timestamp
     */
    pub fn reject_batch(
        ctx: Context<RejectBatch>,
        comment: String,
    ) -> Result<()> {
        let batch = &mut ctx.accounts.batch;
        
        // Only registry authority can reject
        require!(
            ctx.accounts.verifier.key() == ctx.accounts.registry.authority,
            CarbonCreditError::Unauthorized
        );
        
        // Batch must be pending to reject
        require!(
            batch.status == BatchStatus::Pending,
            CarbonCreditError::InvalidStatus
        );
        
        // Update status to rejected
        batch.status = BatchStatus::Rejected;
        
        // Emit rejection event with comment
        emit!(BatchRejected {
            token_id: batch.token_id,
            comment,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    /**
     * Fractionalize a confirmed carbon credit batch
     * 
     * Converts a confirmed batch into fungible SPL tokens, where each token
     * represents one unit of carbon credit. This enables trading and transfer
     * of fractional amounts. Only the batch owner can fractionalize their batch.
     * 
     * The registry acts as the mint authority using a Program Derived Address (PDA)
     * to ensure secure token minting.
     * 
     * @param ctx - FractionalizeBatch context with token accounts
     * @return Result<()> - Success or error status
     * 
     * Requirements:
     * - Only batch owner can fractionalize
     * - Batch must be in Confirmed status
     * - Token mint and accounts must be properly initialized
     * 
     * Emits: BatchFractionalized event with quantity and owner details
     */
    pub fn fractionalize_batch(ctx: Context<FractionalizeBatch>) -> Result<()> {
        let batch = &mut ctx.accounts.batch;
        
        // Only batch owner can fractionalize
        require!(
            ctx.accounts.owner.key() == batch.owner,
            CarbonCreditError::Unauthorized
        );
        
        // Batch must be confirmed to fractionalize
        require!(
            batch.status == BatchStatus::Confirmed,
            CarbonCreditError::InvalidStatus
        );
        
        // Mint tokens equal to the batch quantity
        let registry = &ctx.accounts.registry;
        
        // Create PDA seeds for registry authority
        let seeds = &[b"registry" as &[u8], &[registry.bump]];
        let signer = &[&seeds[..]];
        
        // Set up Cross-Program Invocation (CPI) to mint tokens
        let cpi_accounts = MintTo {
            mint: ctx.accounts.token_mint.to_account_info(),
            to: ctx.accounts.token_account.to_account_info(),
            authority: ctx.accounts.registry.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer);
        
        // Mint tokens (quantity = number of carbon credits)
        mint_to(cpi_ctx, batch.quantity)?;
        
        // Update batch status to fractionalized
        batch.status = BatchStatus::Fractionalized;
        
        // Emit fractionalization event
        emit!(BatchFractionalized {
            token_id: batch.token_id,
            owner: batch.owner,
            quantity: batch.quantity,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }
}

// ============================================================================
// ACCOUNT VALIDATION STRUCTS
// ============================================================================
// These structs define the accounts required for each instruction and their
// validation constraints using Anchor's account validation framework.

/**
 * Initialize instruction accounts
 * 
 * Sets up the registry account with the authority as the signer.
 * The registry uses a PDA derived from the "registry" seed.
 */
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

/**
 * Mint empty batch instruction accounts
 * 
 * Creates a new batch account with a PDA derived from "batch" + token ID.
 * The user pays for account creation and becomes the batch owner.
 */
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

/**
 * Update batch with data instruction accounts
 * 
 * Allows modification of batch data by authority or owner.
 * Validates the batch PDA and registry authority.
 */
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

/**
 * Link with vintage instruction accounts
 * 
 * Links a batch to a project vintage. Only registry authority can perform this action.
 */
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

/**
 * Confirm batch instruction accounts
 * 
 * Confirms a batch after validation. Only registry authority can confirm.
 */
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

/**
 * Reject batch instruction accounts
 * 
 * Rejects a batch with a comment. Only registry authority can reject.
 */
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

/**
 * Fractionalize batch instruction accounts
 * 
 * Converts a confirmed batch into SPL tokens. Requires token mint and
 * destination token account. Registry acts as mint authority via PDA.
 */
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

// ============================================================================
// DATA STRUCTURES
// ============================================================================

/**
 * Registry Account
 * 
 * Central registry that manages the carbon credit tokenization system.
 * Stores the authority public key and tracks batch counters.
 * Uses a PDA for secure authority delegation in token operations.
 */
#[account]
pub struct Registry {
    /// Public key of the registry authority (admin)
    pub authority: Pubkey,
    /// Counter for tracking batch IDs (monotonically increasing)
    pub batch_counter: u64,
    /// Bump seed for PDA generation
    pub bump: u8,
}

impl Registry {
    /// Calculate storage space needed for Registry account
    /// 32 bytes (Pubkey) + 8 bytes (u64) + 1 byte (u8) = 41 bytes
    pub const SIZE: usize = 32 + 8 + 1;
}

/**
 * Batch Account
 * 
 * Represents a carbon credit batch in the system. Each batch contains
 * metadata about the carbon credits and tracks their lifecycle status.
 * Batches can be pending, confirmed, rejected, or fractionalized.
 */
#[account]
pub struct Batch {
    /// Unique identifier for this batch
    pub token_id: u64,
    /// Public key of the batch owner
    pub owner: Pubkey,
    /// Current status of the batch (Pending, Confirmed, Rejected, Fractionalized)
    pub status: BatchStatus,
    /// Number of carbon credits in this batch
    pub quantity: u64,
    /// Serial number for traceability (up to 200 chars)
    pub serial_number: String,
    /// ID linking to the project vintage information
    pub project_vintage_id: u64,
    /// URI pointing to metadata JSON (up to 200 chars)
    pub uri: String,
    /// Bump seed for PDA generation
    pub bump: u8,
}

impl Batch {
    /// Calculate storage space needed for Batch account
    /// Includes space for variable-length strings (serial_number and uri)
    /// 8 + 32 + 1 + 8 + 200 + 8 + 200 + 1 = 458 bytes
    pub const SIZE: usize = 8 + 32 + 1 + 8 + 200 + 8 + 200 + 1;
}

/**
 * Batch Status Enumeration
 * 
 * Represents the different states a carbon credit batch can be in:
 * - Pending: Initial state, awaiting data and verification
 * - Confirmed: Verified and approved, ready for fractionalization
 * - Rejected: Rejected by authority, cannot be fractionalized
 * - Fractionalized: Converted to SPL tokens, cannot be modified
 */
#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq)]
pub enum BatchStatus {
    Pending,
    Confirmed,
    Rejected,
    Fractionalized,
}

// ============================================================================
// EVENTS
// ============================================================================
// Events provide external visibility into program state changes and are
// essential for building user interfaces and monitoring systems.

/**
 * Emitted when a new empty batch is minted
 */
#[event]
pub struct BatchMinted {
    pub token_id: u64,
    pub owner: Pubkey,
    pub timestamp: i64,
}

/**
 * Emitted when batch data is updated with carbon credit information
 */
#[event]
pub struct BatchUpdated {
    pub token_id: u64,
    pub serial_number: String,
    pub quantity: u64,
    pub timestamp: i64,
}

/**
 * Emitted when a batch is linked to a project vintage
 */
#[event]
pub struct BatchLinkedWithVintage {
    pub token_id: u64,
    pub project_vintage_id: u64,
    pub timestamp: i64,
}

/**
 * Emitted when a batch is confirmed by the authority
 */
#[event]
pub struct BatchConfirmed {
    pub token_id: u64,
    pub timestamp: i64,
}

/**
 * Emitted when a batch is rejected by the authority
 */
#[event]
pub struct BatchRejected {
    pub token_id: u64,
    pub comment: String,
    pub timestamp: i64,
}

/**
 * Emitted when a batch is fractionalized into SPL tokens
 */
#[event]
pub struct BatchFractionalized {
    pub token_id: u64,
    pub owner: Pubkey,
    pub quantity: u64,
    pub timestamp: i64,
}

// ============================================================================
// ERROR CODES
// ============================================================================
// Custom error codes provide meaningful feedback when transactions fail.
// Each error includes a descriptive message for debugging and user feedback.

/**
 * Carbon Credit Program Error Codes
 * 
 * These errors help identify specific failure reasons and provide
 * clear feedback to users and developers.
 */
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