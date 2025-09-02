import { useState, useCallback, useMemo, useEffect } from 'react';
import { useConnection, useWallet } from '@solana/wallet-adapter-react';
import { Program, AnchorProvider, setProvider } from '@coral-xyz/anchor';
import { PublicKey, SystemProgram } from '@solana/web3.js';
import { TOKEN_PROGRAM_ID } from '@solana/spl-token';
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

      setProvider(provider);
      return new Program(IDL as any, PROGRAM_ID, provider);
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
      const registryAccount = await program.account.registry.fetch(registryPDA) as any;
      setIsRegistryAdmin(registryAccount.authority.toString() === publicKey.toString());
    } catch (error) {
      // If registry doesn't exist yet, allow the current wallet to initialize it
      setIsRegistryAdmin(true);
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
          systemProgram: SystemProgram.programId,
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
  const mintEmptyBatch = useCallback(async (batchId: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const batchIdBN = new BN(batchId);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        batchIdBN.toArrayLike(Buffer, 'le', 8)
      ]);

      const tx = await program.methods
        .mintEmptyBatch(batchIdBN)
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          user: publicKey,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      toast.success(`Batch ${batchId} minted! TX: ${tx.slice(0, 8)}...`);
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
    batchId: string,
    serialNumber: string,
    quantity: string,
    uri: string
  ) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const batchIdBN = new BN(batchId);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        batchIdBN.toArrayLike(Buffer, 'le', 8)
      ]);

      const tx = await program.methods
        .updateBatchWithData(serialNumber, new BN(quantity), uri)
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          verifier: publicKey,
        })
        .rpc();

      toast.success(`Batch ${batchId} updated! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Link with Vintage
  const linkWithVintage = useCallback(async (batchId: string, vintageId: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const batchIdBN = new BN(batchId);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        batchIdBN.toArrayLike(Buffer, 'le', 8)
      ]);

      const tx = await program.methods
        .linkWithVintage(new BN(vintageId))
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          verifier: publicKey,
        })
        .rpc();

      toast.success(`Batch ${batchId} linked to vintage ${vintageId}! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Confirm Batch
  const confirmBatch = useCallback(async (batchId: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const batchIdBN = new BN(batchId);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        batchIdBN.toArrayLike(Buffer, 'le', 8)
      ]);

      const tx = await program.methods
        .confirmBatch()
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          verifier: publicKey,
        })
        .rpc();

      toast.success(`Batch ${batchId} confirmed! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Reject Batch
  const rejectBatch = useCallback(async (batchId: string, comment: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const batchIdBN = new BN(batchId);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        batchIdBN.toArrayLike(Buffer, 'le', 8)
      ]);

      const tx = await program.methods
        .rejectBatch(comment)
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          verifier: publicKey,
        })
        .rpc();

      toast.success(`Batch ${batchId} rejected! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Fractionalize Batch
  const fractionalizeBatch = useCallback(async (
    batchId: string,
    tokenMint: string,
    tokenAccount: string
  ) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const batchIdBN = new BN(batchId);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        batchIdBN.toArrayLike(Buffer, 'le', 8)
      ]);

      const tx = await program.methods
        .fractionalizeBatch()
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          tokenMint: new PublicKey(tokenMint),
          tokenAccount: new PublicKey(tokenAccount),
          owner: publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .rpc();

      toast.success(`Batch ${batchId} fractionalized! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA]);

  // Query Batch Info
  const queryBatchInfo = useCallback(async (batchId: string): Promise<Batch> => {
    if (!program) {
      throw new Error('Program not initialized');
    }

    try {
      const batchIdBN = new BN(batchId);
      const [batchPDA] = await findPDA([
        Buffer.from('batch'),
        batchIdBN.toArrayLike(Buffer, 'le', 8)
      ]);

      const batchAccount = await program.account.batch.fetch(batchPDA) as any;
      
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
        status,
        quantity: batchAccount.quantity as BN,
        serialNumber: (batchAccount.serialNumber as string) || '',
        projectVintageId: (batchAccount.projectVintageId as BN) || new BN(0),
        uri: (batchAccount.uri as string) || '',
        bump: batchAccount.bump as number,
      };
    } catch (error: any) {
      const errorMessage = error.message || 'Unknown error';
      toast.error(`Error: Batch not found or ${errorMessage}`);
      throw error;
    }
  }, [program, findPDA]);

  return {
    program,
    isRegistryAdmin,
    loading,
    checkRegistryAdmin,
    initializeRegistry,
    mintEmptyBatch,
    updateBatchData,
    linkWithVintage,
    confirmBatch,
    rejectBatch,
    fractionalizeBatch,
    queryBatchInfo,
  };
};
