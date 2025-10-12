import { PublicKey } from '@solana/web3.js';
import IDL_JSON from '../../../programs/anchor/target/idl/carbon_credit_mvp.json';
import type{CarbonCreditMvp} from "../../../programs/anchor/target/types/carbon_credit_mvp.ts"

// Program ID for the Carbon Credit Tokenizer (deployed)
export const PROGRAM_ID = new PublicKey('7TFyk5WD1TtZ8UPcWS5YvPzyqaWPgUeq5vtYM6mMq19o');

// Solana network configuration
export const NETWORK = 'devnet';
export const RPC_ENDPOINT = 'https://api.devnet.solana.com';

// IDL (Interface Definition Language) for the program 
export const IDL = IDL_JSON as CarbonCreditMvp
