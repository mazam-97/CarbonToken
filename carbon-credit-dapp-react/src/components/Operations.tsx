import React, { useState } from 'react';
import { useWallet } from '@solana/wallet-adapter-react';
import { useAnchorProgram } from '../hooks/useAnchorProgram';
import { BatchFormData, Batch } from '../types';
import OperationCard from './OperationCard';
import BatchInfoDisplay from './BatchInfoDisplay';

const Operations: React.FC = () => {
  const { connected } = useWallet();
  const {
    isRegistryAdmin,
    loading,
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
  } = useAnchorProgram();

  const [batchInfo, setBatchInfo] = useState<Batch | null>(null);

  const handleInitializeRegistry = async () => {
    try {
      await initializeRegistry();
    } catch (error) {
      console.error('Failed to initialize registry:', error);
    }
  };

  const handleMintEmptyBatch = async () => {
    try {
      await mintEmptyBatch();
    } catch (error) {
      console.error('Failed to mint batch:', error);
    }
  };

  const handleUpdateBatchData = async (data: BatchFormData) => {
    if (!data.mintAddress || !data.serialNumber || !data.quantity || !data.vintageId) return;
    try {
      await updateBatchData(data.mintAddress, data.serialNumber, data.quantity, data.vintageId);
    } catch (error) {
      console.error('Failed to update batch:', error);
    }
  };

  const handleConfirmBatch = async (data: BatchFormData) => {
    if (!data.mintAddress) return;
    try {
      await confirmBatch(data.mintAddress);
    } catch (error) {
      console.error('Failed to confirm batch:', error);
    }
  };

  const handleRejectBatch = async (data: BatchFormData) => {
    if (!data.mintAddress || !data.comment) return;
    try {
      await rejectBatch(data.mintAddress, data.comment);
    } catch (error) {
      console.error('Failed to reject batch:', error);
    }
  };

  const handleFractionalizeBatch = async (data: BatchFormData) => {
    if (!data.mintAddress) return;
    try {
      await fractionalizeBatch(data.mintAddress);
    } catch (error) {
      console.error('Failed to fractionalize batch:', error);
    }
  };

  const handleQueryBatch = async (data: BatchFormData) => {
    if (!data.mintAddress) return;
    try {
      const info = await queryBatchInfo(data.mintAddress);
      setBatchInfo(info);
    } catch (error) {
      console.error('Failed to query batch:', error);
      setBatchInfo(null);
    }
  };

  const handleCheckSerialNumber = async (data: BatchFormData) => {
    if (!data.serialNumber) return;
    try {
      const isUsed = await checkSerialNumber(data.serialNumber);
      if (isUsed) {
        alert(`Serial number "${data.serialNumber}" is already used!`);
      } else {
        alert(`Serial number "${data.serialNumber}" is available!`);
      }
    } catch (error) {
      console.error('Failed to check serial number:', error);
      alert('Failed to check serial number');
    }
  };

  const handlePauseContract = async () => {
    try {
      await pauseContract();
    } catch (error) {
      console.error('Failed to pause contract:', error);
    }
  };

  const handleUnpauseContract = async () => {
    try {
      await unpauseContract();
    } catch (error) {
      console.error('Failed to unpause contract:', error);
    }
  };

  const handleSetVerifier = async (data: BatchFormData) => {
    if (!data.verifierAddress) return;
    try {
      await setVerifier(data.verifierAddress);
    } catch (error) {
      console.error('Failed to set verifier:', error);
    }
  };

  if (!connected) {
    return (
      <div className="text-center py-12">
        <div className="bg-white rounded-2xl p-8 shadow-xl">
          <h3 className="text-2xl font-bold text-gray-800 mb-4">
            Connect Your Wallet
          </h3>
          <p className="text-gray-600">
            Please connect your wallet to access the Carbon Credit Tokenizer operations.
          </p>
        </div>
      </div>
    );
  }

  return (
    <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
      {/* Initialize Registry */}
      <OperationCard
        title="Initialize Registry"
        description="Set up the carbon credit registry (Admin only)"
        buttonText="Initialize Registry"
        buttonVariant="primary"
        onSubmit={handleInitializeRegistry}
        loading={loading}
        disabled={!isRegistryAdmin}
        fields={[]}
      />

      {/* Mint Empty Batch */}
      <OperationCard
        title="Mint Empty Batch"
        description="Create a new carbon credit batch NFT"
        buttonText="Mint Empty Batch"
        buttonVariant="primary"
        onSubmit={handleMintEmptyBatch}
        loading={loading}
        fields={[]}
      />

      {/* Check Serial Number */}
      <OperationCard
        title="Check Serial Number"
        description="Verify if a serial number is already used"
        buttonText="Check Serial Number"
        buttonVariant="primary"
        onSubmit={handleCheckSerialNumber}
        loading={loading}
        fields={[
          {
            name: 'serialNumber',
            label: 'Serial Number',
            type: 'text',
            placeholder: 'e.g., VCS-001-2024',
            required: true,
          },
        ]}
      />

      {/* Update Batch Data */}
      <OperationCard
        title="Update Batch Data"
        description="Add carbon credit data to an existing batch"
        buttonText="Update Batch"
        buttonVariant="primary"
        onSubmit={handleUpdateBatchData}
        loading={loading}
        fields={[
          {
            name: 'mintAddress',
            label: 'Batch Mint Address',
            type: 'text',
            placeholder: 'Enter batch NFT mint address',
            required: true,
          },
          {
            name: 'serialNumber',
            label: 'Serial Number',
            type: 'text',
            placeholder: 'e.g., VCS-001-2024',
            required: true,
          },
          {
            name: 'quantity',
            label: 'Quantity (tons CO2)',
            type: 'number',
            placeholder: 'e.g., 1000',
            required: true,
          },
          {
            name: 'vintageId',
            label: 'Project Vintage ID',
            type: 'number',
            placeholder: 'e.g., 2024001',
            required: true,
          },
        ]}
      />

      {/* Confirm Batch */}
      <OperationCard
        title="Confirm Batch"
        description="Approve batch for tokenization (Verifier only)"
        buttonText="Confirm Batch"
        buttonVariant="success"
        onSubmit={handleConfirmBatch}
        loading={loading}
        disabled={!isRegistryAdmin}
        fields={[
          {
            name: 'mintAddress',
            label: 'Batch Mint Address',
            type: 'text',
            placeholder: 'Enter batch NFT mint address',
            required: true,
          },
        ]}
      />

      {/* Reject Batch */}
      <OperationCard
        title="Reject Batch"
        description="Reject batch with reason (Verifier only)"
        buttonText="Reject Batch"
        buttonVariant="danger"
        onSubmit={handleRejectBatch}
        loading={loading}
        disabled={!isRegistryAdmin}
        fields={[
          {
            name: 'mintAddress',
            label: 'Batch Mint Address',
            type: 'text',
            placeholder: 'Enter batch NFT mint address',
            required: true,
          },
          {
            name: 'comment',
            label: 'Rejection Reason',
            type: 'textarea',
            placeholder: 'Enter reason for rejection',
            required: true,
          },
        ]}
      />

      {/* Fractionalize Batch */}
      <OperationCard
        title="Fractionalize Batch"
        description="Convert confirmed batch to fungible carbon tokens"
        buttonText="Fractionalize to Tokens"
        buttonVariant="success"
        onSubmit={handleFractionalizeBatch}
        loading={loading}
        fields={[
          {
            name: 'mintAddress',
            label: 'Batch Mint Address',
            type: 'text',
            placeholder: 'Enter batch NFT mint address',
            required: true,
          },
        ]}
      />

      {/* Admin Functions */}
      <OperationCard
        title="Pause Contract"
        description="Emergency pause all contract operations (Admin only)"
        buttonText="Pause Contract"
        buttonVariant="danger"
        onSubmit={handlePauseContract}
        loading={loading}
        disabled={!isRegistryAdmin}
        fields={[]}
      />

      <OperationCard
        title="Unpause Contract"
        description="Resume contract operations (Admin only)"
        buttonText="Unpause Contract"
        buttonVariant="success"
        onSubmit={handleUnpauseContract}
        loading={loading}
        disabled={!isRegistryAdmin}
        fields={[]}
      />

      <OperationCard
        title="Set Verifier"
        description="Assign verifier role to an address (Admin only)"
        buttonText="Set Verifier"
        buttonVariant="primary"
        onSubmit={handleSetVerifier}
        loading={loading}
        disabled={!isRegistryAdmin}
        fields={[
          {
            name: 'verifierAddress',
            label: 'Verifier Address',
            type: 'text',
            placeholder: 'Enter new verifier public key',
            required: true,
          },
        ]}
      />

      {/* Query Batch Info */}
      <div className="md:col-span-2 lg:col-span-3">
        <OperationCard
          title="Query Batch Info"
          description="Retrieve information about a specific batch"
          buttonText="Get Batch Info"
          buttonVariant="primary"
          onSubmit={handleQueryBatch}
          loading={loading}
          fields={[
            {
              name: 'mintAddress',
              label: 'Batch Mint Address',
              type: 'text',
              placeholder: 'Enter batch NFT mint address',
              required: true,
            },
          ]}
        />
        
        {batchInfo && (
          <div className="mt-6">
            <BatchInfoDisplay batch={batchInfo} />
          </div>
        )}
      </div>
    </div>
  );
};

export default Operations;
