#![no_std]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error,
    token, Address, BytesN, Env,
};

#[contract]
pub struct LedgerShieldBank;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Token,
    DailyLimit,
    Kyc(Address),
    DailySpent(Address, u64),
    Receipt(BytesN<32>),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransferReceipt {
    pub request_id: BytesN<32>,
    pub from: Address,
    pub to: Address,
    pub amount: i128,
    pub timestamp: u64,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum BankError {
    NotInitialized = 1,
    InvalidAmount = 2,
    SenderNotVerified = 3,
    RecipientNotVerified = 4,
    DuplicateTransfer = 5,
    DailyLimitExceeded = 6,
}

#[contractimpl]
impl LedgerShieldBank {
    /// Initializes the contract.
    ///
    /// admin:
    /// Bank/compliance administrator.
    ///
    /// token:
    /// Address of the Stellar Asset Contract used for settlement.
    ///
    /// daily_limit:
    /// Maximum amount one address may send during one UTC-style
    /// 24-hour ledger-time period.
    pub fn __constructor(
        env: Env,
        admin: Address,
        token: Address,
        daily_limit: i128,
    ) {
        if daily_limit <= 0 {
            panic_with_error!(&env, BankError::InvalidAmount);
        }

        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage()
            .instance()
            .set(&DataKey::DailyLimit, &daily_limit);
    }

    /// Allows the bank administrator to approve or revoke
    /// an address for transfers.
    ///
    /// No personal KYC information is stored on-chain.
    /// Only the approval state is recorded.
    pub fn set_kyc(
        env: Env,
        admin: Address,
        account: Address,
        approved: bool,
    ) {
        let stored_admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| {
                panic_with_error!(&env, BankError::NotInitialized)
            });

        // Prevent a caller from pretending to be the bank administrator.
        stored_admin.require_auth();

        if admin != stored_admin {
            panic!("administrator address mismatch");
        }

        env.storage()
            .persistent()
            .set(&DataKey::Kyc(account), &approved);
    }

    /// Performs the main LedgerShield transaction.
    ///
    /// Security checks:
    /// 1. Sender must authorize.
    /// 2. Sender must be KYC approved.
    /// 3. Recipient must be KYC approved.
    /// 4. Amount must be positive.
    /// 5. Request ID must not already exist.
    /// 6. Daily limit must not be exceeded.
    ///
    /// If every check succeeds, the contract invokes the
    /// Stellar Asset Contract to transfer the token.
    pub fn secure_transfer(
        env: Env,
        from: Address,
        to: Address,
        amount: i128,
        request_id: BytesN<32>,
    ) -> TransferReceipt {
        // Soroban authorization binds the transaction to the sender.
        from.require_auth();

        if amount <= 0 {
            panic_with_error!(&env, BankError::InvalidAmount);
        }

        let sender_verified: bool = env
            .storage()
            .persistent()
            .get(&DataKey::Kyc(from.clone()))
            .unwrap_or(false);

        if !sender_verified {
            panic_with_error!(&env, BankError::SenderNotVerified);
        }

        let recipient_verified: bool = env
            .storage()
            .persistent()
            .get(&DataKey::Kyc(to.clone()))
            .unwrap_or(false);

        if !recipient_verified {
            panic_with_error!(&env, BankError::RecipientNotVerified);
        }

        // Application request IDs provide idempotency protection.
        // A compromised/retrying backend cannot execute the exact
        // same logical payment twice.
        if env
            .storage()
            .persistent()
            .has(&DataKey::Receipt(request_id.clone()))
        {
            panic_with_error!(&env, BankError::DuplicateTransfer);
        }

        let timestamp = env.ledger().timestamp();

        // Convert the ledger timestamp into a 24-hour period identifier.
        let day = timestamp / 86_400;

        let daily_key = DataKey::DailySpent(from.clone(), day);

        let already_spent: i128 = env
            .storage()
            .persistent()
            .get(&daily_key)
            .unwrap_or(0);

        let daily_limit: i128 = env
            .storage()
            .instance()
            .get(&DataKey::DailyLimit)
            .unwrap_or_else(|| {
                panic_with_error!(&env, BankError::NotInitialized)
            });

        let new_total = already_spent
            .checked_add(amount)
            .unwrap_or_else(|| {
                panic_with_error!(&env, BankError::DailyLimitExceeded)
            });

        if new_total > daily_limit {
            panic_with_error!(&env, BankError::DailyLimitExceeded);
        }

        let token_address: Address = env
            .storage()
            .instance()
            .get(&DataKey::Token)
            .unwrap_or_else(|| {
                panic_with_error!(&env, BankError::NotInitialized)
            });

        // Interact with the Stellar Asset Contract.
        let token_client = token::Client::new(&env, &token_address);

        token_client.transfer(
            &from,
            &to,
            &amount,
        );

        env.storage()
            .persistent()
            .set(&daily_key, &new_total);

        let receipt = TransferReceipt {
            request_id: request_id.clone(),
            from,
            to,
            amount,
            timestamp,
        };

        env.storage()
            .persistent()
            .set(&DataKey::Receipt(request_id), &receipt);

        receipt
    }

    /// Returns the immutable application-level transfer receipt
    /// associated with a request ID.
    pub fn receipt(
        env: Env,
        request_id: BytesN<32>,
    ) -> Option<TransferReceipt> {
        env.storage()
            .persistent()
            .get(&DataKey::Receipt(request_id))
    }

    /// Returns how much an account has transferred during
    /// a specific 24-hour ledger period.
    pub fn spent_today(
        env: Env,
        account: Address,
    ) -> i128 {
        let day = env.ledger().timestamp() / 86_400;

        env.storage()
            .persistent()
            .get(&DataKey::DailySpent(account, day))
            .unwrap_or(0)
    }

    /// Returns whether the specified address is KYC approved.
    pub fn is_verified(
        env: Env,
        account: Address,
    ) -> bool {
        env.storage()
            .persistent()
            .get(&DataKey::Kyc(account))
            .unwrap_or(false)
    }
}

mod test;