import { useState, useCallback, useMemo, useEffect } from 'react';
import { useConnection, useWallet } from '@solana/wallet-adapter-react';
import { Program, AnchorProvider, setProvider } from '@coral-xyz/anchor';
import { PublicKey, SystemProgram, Keypair } from '@solana/web3.js';
import { TOKEN_PROGRAM_ID, ASSOCIATED_TOKEN_PROGRAM_ID } from '@solana/spl-token';
import BN from 'bn.js';
import toast from 'react-hot-toast';

import { PROGRAM_ID, IDL } from '../config/program';
import { Batch, BatchStatus } from '../types';

export const useAnchorProgram = () => {
  const { connection } = useConnection();
  const { publicKey, signTransaction, signAllTransactions } = useWallet();
  const [isRegistryAdmin, setIsRegistryAdmin] = useState(false);
  const [loading, setLoading] = useState(false);

  // Create program instance
  const program = useMemo(() => {
    if (!publicKey || !signTransaction || !signAllTransactions) return null;

    try {
      const wallet = {
        publicKey,
        signTransaction,
        signAllTransactions,
      };

      const provider = new AnchorProvider(connection, wallet, {
        commitment: 'confirmed',
        preflightCommitment: 'confirmed',
      });
      console.log('provider',provider);
      setProvider(provider);
      return new Program(IDL, provider);
    } catch (error: any) {
      console.error('Error creating program:', error);
      toast.error(`Program initialization error: ${error.message}`);
      return null;
    }
  }, [connection, publicKey, signTransaction, signAllTransactions]);

  // Utility function to find PDA
  const findPDA = useCallback(async (seeds: (Buffer | Uint8Array)[]) => {
    return await PublicKey.findProgramAddress(seeds, PROGRAM_ID);
  }, []);

  // Check if current wallet is registry admin
  const checkRegistryAdmin = useCallback(async () => {
    if (!program || !publicKey) {
      setIsRegistryAdmin(false);
      return;
    }

    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const registryAccount = await (program as any).account.registry.fetch(registryPDA);
      setIsRegistryAdmin(registryAccount.authority.toString() === publicKey.toString());
    } catch (error) {
      // If registry doesn't exist yet, allow the current wallet to initialize it
      setIsRegistryAdmin(true);
      console.log('in checkregistryadmin catch block')
    }
  }, [program, publicKey, findPDA]);

  // Check registry admin status when program becomes available
  useEffect(() => {
    if (program && publicKey) {
      checkRegistryAdmin();
    }
  }, [program, publicKey, checkRegistryAdmin]);

  // Initialize Registry
  const initializeRegistry = useCallback(async () => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);

      const tx = await program.methods
        .initialize()
        .accounts({
          registry: registryPDA,
          authority: publicKey,
          system_program: SystemProgram.programId,
        })
        .rpc();

      toast.success(`Registry initialized! TX: ${tx.slice(0, 8)}...`);
      setIsRegistryAdmin(true);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Mint Empty Batch
  const mintEmptyBatch = useCallback(async () => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      
      // Generate a new keypair for the batch NFT mint
      const mintKeypair = Keypair.generate();
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        mintKeypair.publicKey.toBuffer()
      ]);

      // Get or create associated token account
      const [tokenAccount] = await PublicKey.findProgramAddress(
        [
          publicKey.toBuffer(),
          TOKEN_PROGRAM_ID.toBuffer(),
          mintKeypair.publicKey.toBuffer(),
        ],
        ASSOCIATED_TOKEN_PROGRAM_ID
      );

      const tx = await program.methods
        .mint_empty_batch()
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          mint: mintKeypair.publicKey,
          token_account: tokenAccount,
          user: publicKey,
          system_program: SystemProgram.programId,
          token_program: TOKEN_PROGRAM_ID,
          associated_token_program: ASSOCIATED_TOKEN_PROGRAM_ID,
          rent: new PublicKey('SysvarRent111111111111111111111111111111111'),
        })
        .rpc();

      toast.success(`Batch minted! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Update Batch Data
  const updateBatchData = useCallback(async (
    mintAddress: string,
    serialNumber: string,
    quantity: string,
    projectVintageId: string
  ) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const mintKey = new PublicKey(mintAddress);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        mintKey.toBuffer()
      ]);

      const tx = await program.methods
        .update_batch_data(serialNumber, new BN(quantity), new BN(projectVintageId))
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          verifier: publicKey,
        })
        .rpc();

      toast.success(`Batch updated! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Confirm Batch
  const confirmBatch = useCallback(async (mintAddress: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const mintKey = new PublicKey(mintAddress);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        mintKey.toBuffer()
      ]);
      
      // Get the batch account to find serial number for serial tracker
      const batchAccount = await (program as any).account.batch.fetch(batchPDA);
      const [serialTrackerPDA] = await findPDA([
        Buffer.from('serial'),
        Buffer.from(batchAccount.serialNumber)
      ]);

      const tx = await program.methods
        .confirm_batch()
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          serial_tracker: serialTrackerPDA,
          verifier: publicKey,
          system_program: SystemProgram.programId,
        })
        .rpc();

      toast.success(`Batch confirmed! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Reject Batch
  const rejectBatch = useCallback(async (mintAddress: string, comment: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const mintKey = new PublicKey(mintAddress);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        mintKey.toBuffer()
      ]);

      const tx = await program.methods
        .reject_batch(comment)
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          verifier: publicKey,
        })
        .rpc();

      toast.success(`Batch rejected! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Fractionalize Batch
  const fractionalizeBatch = useCallback(async (mintAddress: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const mintKey = new PublicKey(mintAddress);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        mintKey.toBuffer()
      ]);

      // Get batch account to get project vintage ID
      const batchAccount = await (program as any).account.batch.fetch(batchPDA);
      
      // Derive carbon token mint PDA
      const [carbonTokenMintPDA] = await findPDA([
        Buffer.from('carbon_token'),
        batchAccount.projectVintageId.toArrayLike(Buffer, 'le', 8)
      ]);

      // Get or create associated token account for carbon tokens
      const [carbonTokenAccount] = await PublicKey.findProgramAddress(
        [
          publicKey.toBuffer(),
          TOKEN_PROGRAM_ID.toBuffer(),
          carbonTokenMintPDA.toBuffer(),
        ],
        ASSOCIATED_TOKEN_PROGRAM_ID
      );

      // Get NFT token account (should exist from mint)
      const [nftTokenAccount] = await PublicKey.findProgramAddress(
        [
          publicKey.toBuffer(),
          TOKEN_PROGRAM_ID.toBuffer(),
          mintKey.toBuffer(),
        ],
        ASSOCIATED_TOKEN_PROGRAM_ID
      );

      // Get escrow NFT account
      const [escrowNftAccount] = await PublicKey.findProgramAddress(
        [
          registryPDA.toBuffer(),
          Buffer.from([6, 221, 246, 225, 215, 101, 161, 147, 217, 203, 225, 70, 206, 235, 121, 172, 28, 180, 133, 237, 95, 91, 55, 145, 58, 140, 245, 133, 126, 255, 0, 169]),
          mintKey.toBuffer(),
        ],
        TOKEN_PROGRAM_ID
      );

      const tx = await program.methods
        .fractionalize_batch()
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          nft_token_account: nftTokenAccount,
          nft_mint: mintKey,
          escrow_nft_account: escrowNftAccount,
          carbon_token_mint: carbonTokenMintPDA,
          carbon_token_account: carbonTokenAccount,
          owner: publicKey,
          token_program: TOKEN_PROGRAM_ID,
          associated_token_program: ASSOCIATED_TOKEN_PROGRAM_ID,
          system_program: SystemProgram.programId,
          rent: new PublicKey('SysvarRent111111111111111111111111111111111'),
        })
        .rpc();

      toast.success(`Batch fractionalized! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Query Batch Info
  const queryBatchInfo = useCallback(async (mintAddress: string): Promise<Batch> => {
    if (!program) {
      throw new Error('Program not initialized');
    }

    try {
      const mintKey = new PublicKey(mintAddress);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        mintKey.toBuffer()
      ]);

      const batchAccount = await (program as any).account.batch.fetch(batchPDA);
      
      // Convert status from program format to our enum
      let status = BatchStatus.Pending;
      if (batchAccount.status && typeof batchAccount.status === 'object') {
        // Handle different status representations
        if ('pending' in batchAccount.status) status = BatchStatus.Pending;
        else if ('confirmed' in batchAccount.status) status = BatchStatus.Confirmed;
        else if ('rejected' in batchAccount.status) status = BatchStatus.Rejected;
        else if ('fractionalized' in batchAccount.status) status = BatchStatus.Fractionalized;
        else {
          // Fallback: try to get the first key
          const statusKeys = Object.keys(batchAccount.status);
          if (statusKeys.length > 0) {
            const statusKey = statusKeys[0].toLowerCase();
            switch (statusKey) {
              case 'pending': status = BatchStatus.Pending; break;
              case 'confirmed': status = BatchStatus.Confirmed; break;
              case 'rejected': status = BatchStatus.Rejected; break;
              case 'fractionalized': status = BatchStatus.Fractionalized; break;
              default: status = BatchStatus.Pending;
            }
          }
        }
      }

      return {
        tokenId: batchAccount.tokenId as BN,
        owner: batchAccount.owner as PublicKey,
        mint: batchAccount.mint as PublicKey,
        status,
        serialNumber: (batchAccount.serialNumber as string) || '',
        quantity: batchAccount.quantity as BN,
        projectVintageId: (batchAccount.projectVintageId as BN) || new BN(0),
        bump: batchAccount.bump as number,
      };
    } catch (error: any) {
      const errorMessage = error.message || 'Unknown error';
      toast.error(`Error: Batch not found or ${errorMessage}`);
      throw error;
    }
  }, [program, findPDA]);

  // Check Serial Number
  const checkSerialNumber = useCallback(async (serialNumber: string): Promise<boolean> => {
    if (!program) {
      throw new Error('Program not initialized');
    }

    try {
      const [serialTrackerPDA] = await findPDA([
        Buffer.from('serial'),
        Buffer.from(serialNumber)
      ]);

      const result = await program.methods
        .check_serial_number(serialNumber)
        .accounts({
          serial_tracker: serialTrackerPDA,
        })
        .view();

      return result as boolean;
    } catch (error: any) {
      console.error('Error checking serial number:', error);
      return false;
    }
  }, [program, findPDA]);

  // Admin: Pause Contract
  const pauseContract = useCallback(async () => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);

      const tx = await program.methods
        .pause()
        .accounts({
          registry: registryPDA,
          authority: publicKey,
        })
        .rpc();

      toast.success(`Contract paused! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Admin: Unpause Contract
  const unpauseContract = useCallback(async () => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);

      const tx = await program.methods
        .unpause()
        .accounts({
          registry: registryPDA,
          authority: publicKey,
        })
        .rpc();

      toast.success(`Contract unpaused! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Admin: Set Verifier
  const setVerifier = useCallback(async (newVerifierAddress: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const newVerifier = new PublicKey(newVerifierAddress);

      const tx = await program.methods
        .set_verifier(newVerifier)
        .accounts({
          registry: registryPDA,
          authority: publicKey,
        })
        .rpc();

      toast.success(`Verifier set! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  return {
    program,
    isRegistryAdmin,
    loading,
    checkRegistryAdmin,
    initializeRegistry,
    mintEmptyBatch,
    updateBatchData,
    confirmBatch,
    rejectBatch,
    fractionalizeBatch,
    queryBatchInfo,
    checkSerialNumber,
    pauseContract,
    unpauseContract,
    setVerifier,
  };
};
