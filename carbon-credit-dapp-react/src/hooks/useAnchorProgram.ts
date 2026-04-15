import { useState, useCallback, useMemo, useEffect } from 'react';
import { useConnection, useWallet } from '@solana/wallet-adapter-react';
import { Program, AnchorProvider } from '@coral-xyz/anchor';
import { Connection, Keypair, PublicKey, SystemProgram } from '@solana/web3.js';

const SYSVAR_RENT = new PublicKey('SysvarRent111111111111111111111111111111111');
import {
  ASSOCIATED_TOKEN_PROGRAM_ID,
  TOKEN_PROGRAM_ID,
  getAssociatedTokenAddress,
} from '@solana/spl-token';
import BN from 'bn.js';
import toast from 'react-hot-toast';

import { PROGRAM_ID, IDL } from '../config/program';
import { Batch, BatchStatus } from '../types';

/** Byte offset of `nft_mint` in a serialized `Batch` account (after Anchor discriminator). */
const BATCH_NFT_MINT_MEMCMP_OFFSET = 8;

/**
 * Resolve batch account by NFT mint.
 *
 * Current program uses PDA seeds `["batch", nft_mint]`.
 * Some earlier client logic assumed `["batch", token_id]`.
 * We support both by trying current PDA first, then falling back to memcmp scan.
 */
async function resolveBatchFromNftMint(
  connection: Connection,
  programId: PublicKey,
  nftMint: PublicKey
): Promise<{ tokenId: BN; batchPda: PublicKey }> {
  // 1) Current program layout: ["batch", nft_mint]
  const [batchPdaFromMint] = PublicKey.findProgramAddressSync(
    [Buffer.from('batch'), nftMint.toBuffer()],
    programId
  );
  const batchAccountInfo = await connection.getAccountInfo(batchPdaFromMint);
  if (batchAccountInfo?.data) {
    const tokenId = new BN(
      Buffer.from(batchAccountInfo.data.subarray(8 + 32, 8 + 32 + 8)),
      'le'
    );
    return { tokenId, batchPda: batchPdaFromMint };
  }

  // 2) Fallback: scan by `nft_mint` for legacy layouts.
  const accounts = await connection.getProgramAccounts(programId, {
    filters: [
      { memcmp: { offset: BATCH_NFT_MINT_MEMCMP_OFFSET, bytes: nftMint.toBase58() } },
    ],
  });

  if (accounts.length === 0) {
    throw new Error('No batch found for this NFT mint. Check cluster and mint address.');
  }

  const raw = accounts[0].account.data;
  const tokenId = new BN(Buffer.from(raw.subarray(8 + 32, 8 + 32 + 8)), 'le');
  return { tokenId, batchPda: accounts[0].pubkey };
}

/** Metaplex Token Metadata program (metadata + master edition PDAs). */
const TOKEN_METADATA_PROGRAM_ID = new PublicKey(
  'metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s'
);

function metadataPda(mint: PublicKey): PublicKey {
  const [pda] = PublicKey.findProgramAddressSync(
    [
      Buffer.from('metadata'),
      TOKEN_METADATA_PROGRAM_ID.toBuffer(),
      mint.toBuffer(),
    ],
    TOKEN_METADATA_PROGRAM_ID
  );
  return pda;
}

function masterEditionPda(mint: PublicKey): PublicKey {
  const [pda] = PublicKey.findProgramAddressSync(
    [
      Buffer.from('metadata'),
      TOKEN_METADATA_PROGRAM_ID.toBuffer(),
      mint.toBuffer(),
      Buffer.from('edition'),
    ],
    TOKEN_METADATA_PROGRAM_ID
  );
  return pda;
}

export const useAnchorProgram = () => {
  const { connection } = useConnection();
  const { publicKey, signTransaction, signAllTransactions } = useWallet();
  const [isRegistryAdmin, setIsRegistryAdmin] = useState(false);
  const [loading, setLoading] = useState(false);

  // Anchor 0.30+: Program(idl, provider) — program id is read from IDL `address` (do not pass PROGRAM_ID here).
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

      // Loose cast: generic `Idl` + Anchor’s method builders otherwise hit “excessively deep” types.
      return new Program(IDL, provider) as any;
    } catch (error: any) {
      console.error('Error creating program:', error);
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

      // Check if registry already exists
      try {
        await program.account.registry.fetch(registryPDA);
        toast.success('Registry already exists!');
        setIsRegistryAdmin(true);
        return;
      } catch {
        // Registry doesn't exist, proceed with initialization
      }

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

  /** Matches on-chain `mint_batch_nft`: new SPL mint + Metaplex metadata + batch PDA. */
  const mintBatchNft = useCallback(
    async (name: string, symbol: string, uri: string) => {
      if (!program || !publicKey) {
        throw new Error('Wallet not connected');
      }

      // Validate symbol length (Metaplex limit: 10 characters max)
      if (symbol.length > 10) {
        throw new Error('NFT symbol must be 10 characters or less');
      }

      setLoading(true);
      try {
        const mintKeypair = Keypair.generate();
        const nftMint = mintKeypair.publicKey;

        const [registryPDA] = await findPDA([Buffer.from('registry')]);
        const nftTokenAccount = await getAssociatedTokenAddress(nftMint, publicKey);
        const metadata = metadataPda(nftMint);
        const masterEdition = masterEditionPda(nftMint);
        const [batchData] = await PublicKey.findProgramAddress(
          [Buffer.from('batch'), nftMint.toBuffer()],
          PROGRAM_ID
        );

        const tx = await program.methods
          .mintBatchNft(name, symbol, uri)
          .accounts({
            user: publicKey,
            nftMint,
            nftTokenAccount,
            metadata,
            masterEdition,
            batchData,
            registry: registryPDA,
            systemProgram: SystemProgram.programId,
            tokenProgram: TOKEN_PROGRAM_ID,
            associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
            tokenMetadataProgram: TOKEN_METADATA_PROGRAM_ID,
            rent: SYSVAR_RENT,
          })
          .signers([mintKeypair])
          .rpc();

        toast.success(
          `Batch NFT minted! Mint: ${nftMint.toBase58().slice(0, 8)}… TX: ${tx.slice(0, 8)}…`
        );
        return { tx, nftMint };
      } catch (error: any) {
        toast.error(`Error: ${error.message}`);
        throw error;
      } finally {
        setLoading(false);
      }
    },
    [program, publicKey, findPDA]
  );

  // Update Batch Data
  const updateBatchData = useCallback(async (
    batchNftMint: string,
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
      const mintPk = new PublicKey(batchNftMint);
      const { batchPda: batchPDA } = await resolveBatchFromNftMint(
        connection,
        PROGRAM_ID,
        mintPk
      );

      const tx = await program.methods
        .updateBatchWithData(serialNumber, new BN(quantity), uri)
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
  }, [program, publicKey, findPDA, connection]);

  // Link with Vintage
  const linkWithVintage = useCallback(async (batchNftMint: string, vintageId: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const mintPk = new PublicKey(batchNftMint);
      const { batchPda: batchPDA } = await resolveBatchFromNftMint(
        connection,
        PROGRAM_ID,
        mintPk
      );

      const tx = await program.methods
        .linkWithVintage(new BN(vintageId))
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          verifier: publicKey,
        })
        .rpc();

      toast.success(`Batch linked to vintage ${vintageId}! TX: ${tx.slice(0, 8)}...`);
      return tx;
    } catch (error: any) {
      toast.error(`Error: ${error.message}`);
      throw error;
    } finally {
      setLoading(false);
    }
  }, [program, publicKey, findPDA, connection]);

  // Confirm Batch
  const confirmBatch = useCallback(async (batchNftMint: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const mintPk = new PublicKey(batchNftMint);
      const { batchPda: batchPDA } = await resolveBatchFromNftMint(
        connection,
        PROGRAM_ID,
        mintPk
      );

      const tx = await program.methods
        .confirmBatch()
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          verifier: publicKey,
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
  }, [program, publicKey, findPDA, connection]);

  // Reject Batch
  const rejectBatch = useCallback(async (batchNftMint: string, comment: string) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const mintPk = new PublicKey(batchNftMint);
      const { batchPda: batchPDA } = await resolveBatchFromNftMint(
        connection,
        PROGRAM_ID,
        mintPk
      );

      const tx = await program.methods
        .rejectBatch(comment)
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
  }, [program, publicKey, findPDA, connection]);

  // Fractionalize Batch
  const fractionalizeBatch = useCallback(async (
    batchNftMint: string,
    tokenName: string,
    tokenSymbol: string
  ) => {
    if (!program || !publicKey) {
      throw new Error('Wallet not connected');
    }

    setLoading(true);
    try {
      const [registryPDA] = await findPDA([Buffer.from('registry')]);
      const mintPk = new PublicKey(batchNftMint);
      const { tokenId, batchPda: batchPDA } = await resolveBatchFromNftMint(
        connection,
        PROGRAM_ID,
        mintPk
      );
      const [fractionalMintPda] = PublicKey.findProgramAddressSync(
        [Buffer.from('fractional_mint'), tokenId.toArrayLike(Buffer, 'le', 8)],
        PROGRAM_ID
      );
      const sourceTokenAccount = await getAssociatedTokenAddress(mintPk, publicKey);
      const fractionalTokenAccount = await getAssociatedTokenAddress(
        fractionalMintPda,
        publicKey
      );

      const tx = await program.methods
        .fractionalizeBatch(tokenName, tokenSymbol, tokenId)
        .accounts({
          registry: registryPDA,
          batch: batchPDA,
          nftMint: mintPk,
          sourceTokenAccount,
          tokenMint: fractionalMintPda,
          tokenAccount: fractionalTokenAccount,
          owner: publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
          associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
          rent: SYSVAR_RENT,
          systemProgram: SystemProgram.programId,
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
  }, [program, publicKey, findPDA, connection]);

  /** `batchNftMint` is the batch NFT mint pubkey (base58). Batch PDA is `["batch", token_id]`. */
  const queryBatchInfo = useCallback(async (batchNftMint: string): Promise<Batch> => {
    if (!program) {
      throw new Error('Program not initialized');
    }

    try {
      const mintPk = new PublicKey(batchNftMint);
      const { batchPda: batchPDA } = await resolveBatchFromNftMint(
        connection,
        PROGRAM_ID,
        mintPk
      );

      const batchAccount = await program.account.batch.fetch(batchPDA) as any;

      let status = BatchStatus.Pending;
      if (batchAccount.status && typeof batchAccount.status === 'object') {
        if ('pending' in batchAccount.status) status = BatchStatus.Pending;
        else if ('confirmed' in batchAccount.status) status = BatchStatus.Confirmed;
        else if ('fractionalized' in batchAccount.status) status = BatchStatus.Fractionalized;
        else {
          const statusKeys = Object.keys(batchAccount.status);
          if (statusKeys.length > 0) {
            const statusKey = statusKeys[0].toLowerCase();
            switch (statusKey) {
              case 'pending':
                status = BatchStatus.Pending;
                break;
              case 'confirmed':
                status = BatchStatus.Confirmed;
                break;
              case 'fractionalized':
                status = BatchStatus.Fractionalized;
                break;
              default:
                status = BatchStatus.Pending;
            }
          }
        }
      }

      return {
        nftMint: batchAccount.nftMint as PublicKey,
        tokenId: batchAccount.tokenId as BN,
        owner: batchAccount.owner as PublicKey,
        status,
        quantity: batchAccount.quantity as BN,
        serialNumber: (batchAccount.serialNumber as string) || '',
        projectVintageId: (batchAccount.projectVintageId as BN) || new BN(0),
        uri: (batchAccount.uri as string) || '',
      };
    } catch (error: any) {
      const errorMessage = error.message || 'Unknown error';
      toast.error(`Error: Batch not found or ${errorMessage}`);
      throw error;
    }
  }, [program, connection]);

  return {
    program,
    isRegistryAdmin,
    loading,
    checkRegistryAdmin,
    initializeRegistry,
    mintBatchNft,
    updateBatchData,
    linkWithVintage,
    confirmBatch,
    rejectBatch,
    fractionalizeBatch,
    queryBatchInfo,
  };
};
