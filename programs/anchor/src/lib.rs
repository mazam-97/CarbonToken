mod types; 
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
