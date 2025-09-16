import { PublicKey } from '@solana/web3.js';
import BN from 'bn.js';

export interface Registry {
  authority: PublicKey;
  verifier: PublicKey;
  batchCounter: BN;
  paused: boolean;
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
  mint: PublicKey;
  status: BatchStatus;
  serialNumber: string;
  quantity: BN;
  projectVintageId: BN;
  bump: number;
}

export interface SerialNumberTracker {
  isUsed: boolean;
  batchTokenId: BN;
  confirmedAt: BN;
}

export interface BatchFormData {
  mintAddress?: string;
  serialNumber?: string;
  quantity?: string;
  vintageId?: string;
  comment?: string;
  verifierAddress?: string;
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
