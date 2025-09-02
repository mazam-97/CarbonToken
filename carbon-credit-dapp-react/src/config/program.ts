import { PublicKey } from '@solana/web3.js';

// Program ID for the Carbon Credit Tokenizer (deployed)
export const PROGRAM_ID = new PublicKey('EtV14c4BbNT9Za2LYyzX6kcGFFYcfXtpUF83UZrEDpq1');

// Solana network configuration
export const NETWORK = 'devnet';
export const RPC_ENDPOINT = 'https://api.devnet.solana.com';

// IDL (Interface Definition Language) for the program
export const IDL = {
  version: "0.1.0",
  name: "carbon_credit_tokenizer",
  instructions: [
    {
      name: "initialize",
      accounts: [
        { name: "registry", isMut: true, isSigner: false },
        { name: "authority", isMut: true, isSigner: true },
        { name: "systemProgram", isMut: false, isSigner: false }
      ],
      args: []
    },
    {
      name: "mintEmptyBatch",
      accounts: [
        { name: "registry", isMut: true, isSigner: false },
        { name: "batch", isMut: true, isSigner: false },
        { name: "user", isMut: true, isSigner: true },
        { name: "systemProgram", isMut: false, isSigner: false }
      ],
      args: [
        { name: "nextId", type: "u64" }
      ]
    },
    {
      name: "updateBatchWithData",
      accounts: [
        { name: "registry", isMut: false, isSigner: false },
        { name: "batch", isMut: true, isSigner: false },
        { name: "verifier", isMut: false, isSigner: true }
      ],
      args: [
        { name: "serialNumber", type: "string" },
        { name: "quantity", type: "u64" },
        { name: "uri", type: "string" }
      ]
    },
    {
      name: "linkWithVintage",
      accounts: [
        { name: "registry", isMut: false, isSigner: false },
        { name: "batch", isMut: true, isSigner: false },
        { name: "verifier", isMut: false, isSigner: true }
      ],
      args: [
        { name: "projectVintageId", type: "u64" }
      ]
    },
    {
      name: "confirmBatch",
      accounts: [
        { name: "registry", isMut: false, isSigner: false },
        { name: "batch", isMut: true, isSigner: false },
        { name: "verifier", isMut: false, isSigner: true }
      ],
      args: []
    },
    {
      name: "rejectBatch",
      accounts: [
        { name: "registry", isMut: false, isSigner: false },
        { name: "batch", isMut: true, isSigner: false },
        { name: "verifier", isMut: false, isSigner: true }
      ],
      args: [
        { name: "comment", type: "string" }
      ]
    },
    {
      name: "fractionalizeBatch",
      accounts: [
        { name: "registry", isMut: false, isSigner: false },
        { name: "batch", isMut: true, isSigner: false },
        { name: "tokenMint", isMut: true, isSigner: false },
        { name: "tokenAccount", isMut: true, isSigner: false },
        { name: "owner", isMut: false, isSigner: true },
        { name: "tokenProgram", isMut: false, isSigner: false }
      ],
      args: []
    }
  ],
  accounts: [
    {
      name: "Registry",
      type: {
        kind: "struct",
        fields: [
          { name: "authority", type: "publicKey" },
          { name: "batchCounter", type: "u64" },
          { name: "bump", type: "u8" }
        ]
      }
    },
    {
      name: "Batch",
      type: {
        kind: "struct", 
        fields: [
          { name: "tokenId", type: "u64" },
          { name: "owner", type: "publicKey" },
          { name: "status", type: {
            defined: "BatchStatus"
          }},
          { name: "quantity", type: "u64" },
          { name: "serialNumber", type: "string" },
          { name: "projectVintageId", type: "u64" },
          { name: "uri", type: "string" },
          { name: "bump", type: "u8" }
        ]
      }
    }
  ],
  types: [
    {
      name: "BatchStatus",
      type: {
        kind: "enum",
        variants: [
          { name: "Pending" },
          { name: "Confirmed" },
          { name: "Rejected" },
          { name: "Fractionalized" }
        ]
      }
    }
  ]
};
