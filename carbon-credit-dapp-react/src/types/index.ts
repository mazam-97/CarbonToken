import { PublicKey } from '@solana/web3.js';
import BN from 'bn.js';

export interface Registry {
  authority: PublicKey;
  batchCounter: BN;
  bump: number;
}

export enum BatchStatus {
  Pending = 'Pending',
  Confirmed = 'Confirmed',
  Rejected = 'Rejected',
  Fractionalized = 'Fractionalized',
}

export interface Batch {
  tokenId: BN;
  owner: PublicKey;
  status: BatchStatus;
  quantity: BN;
  serialNumber: string;
  projectVintageId: BN;
  uri: string;
  bump: number;
}

export interface BatchFormData {
  batchId: string;
  serialNumber?: string;
  quantity?: string;
  uri?: string;
  vintageId?: string;
  comment?: string;
  tokenMint?: string;
  tokenAccount?: string;
}

export interface WalletContextState {
  connected: boolean;
  publicKey: PublicKey | null;
  connecting: boolean;
  disconnecting: boolean;
  connect: () => Promise<void>;
  disconnect: () => Promise<void>;
}

export type StatusType = 'success' | 'error' | 'info' | 'loading';
