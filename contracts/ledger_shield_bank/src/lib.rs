#![no_std]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype,
    panic_with_error, token, Address, BytesN, Env,
};

#[contract]
pub struct LedgerShieldBank;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Token,
    DailyLimit,
    Initialized,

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
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum BankError {
    NotInitialized = 1,
    AlreadyInitialized = 2,
    InvalidAmount = 3,
    SenderNotVerified = 4,
    RecipientNotVerified = 5,
    DuplicateTransfer = 6,
    DailyLimitExceeded = 7,
    Unauthorized = 8,
}

#[contractimpl]
impl LedgerShieldBank {

    // -------------------------------------------------
    // CONTRACT CONSTRUCTOR
    // -------------------------------------------------
    //
    // No arguments are required when deploying.
    //
    // All bank configuration is performed using
    // initialize() after deployment.
    //
    pub fn __constructor(env: Env) {
        env.storage()
            .instance()
            .set(&DataKey::Initialized, &false);
    }

    // -------------------------------------------------
    // INITIALIZE BANK
    // -------------------------------------------------

    pub fn initialize(
        env: Env,
        admin: Address,
        token: Address,
        daily_limit: i128,
    ) {
        let initialized: bool = env
            .storage()
            .instance()
            .get(&DataKey::Initialized)
            .unwrap_or(false);

        if initialized {
            panic_with_error!(
                &env,
                BankError::AlreadyInitialized
            );
        }

        if daily_limit <= 0 {
            panic_with_error!(
                &env,
                BankError::InvalidAmount
            );
        }

        // Admin must authorize the initialization.
        admin.require_auth();

        env.storage()
            .instance()
            .set(&DataKey::Admin, &admin);

        env.storage()
            .instance()
            .set(&DataKey::Token, &token);

        env.storage()
            .instance()
            .set(&DataKey::DailyLimit, &daily_limit);

        env.storage()
            .instance()
            .set(&DataKey::Initialized, &true);
    }

    // -------------------------------------------------
    // KYC MANAGEMENT
    // -------------------------------------------------

    pub fn set_kyc(
        env: Env,
        admin: Address,
        account: Address,
        approved: bool,
    ) {
        Self::require_initialized(&env);

        let stored_admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap();

        stored_admin.require_auth();

        if admin != stored_admin {
            panic_with_error!(
                &env,
                BankError::Unauthorized
            );
        }

        env.storage()
            .persistent()
            .set(
                &DataKey::Kyc(account),
                &approved
            );
    }

    // -------------------------------------------------
    // SECURE MONEY TRANSFER
    // -------------------------------------------------

    pub fn secure_transfer(
        env: Env,
        from: Address,
        to: Address,
        amount: i128,
        request_id: BytesN<32>,
    ) -> TransferReceipt {
        Self::require_initialized(&env);

        // Sender must authorize the transaction.
        from.require_auth();

        // Prevent zero or negative transfers.
        if amount <= 0 {
            panic_with_error!(
                &env,
                BankError::InvalidAmount
            );
        }

        // ---------------------------------------------
        // VERIFY SENDER KYC
        // ---------------------------------------------

        let sender_verified: bool = env
            .storage()
            .persistent()
            .get(&DataKey::Kyc(from.clone()))
            .unwrap_or(false);

        if !sender_verified {
            panic_with_error!(
                &env,
                BankError::SenderNotVerified
            );
        }

        // ---------------------------------------------
        // VERIFY RECIPIENT KYC
        // ---------------------------------------------

        let recipient_verified: bool = env
            .storage()
            .persistent()
            .get(&DataKey::Kyc(to.clone()))
            .unwrap_or(false);

        if !recipient_verified {
            panic_with_error!(
                &env,
                BankError::RecipientNotVerified
            );
        }

        // ---------------------------------------------
        // DUPLICATE TRANSACTION PROTECTION
        // ---------------------------------------------

        let receipt_key =
            DataKey::Receipt(request_id.clone());

        if env
            .storage()
            .persistent()
            .has(&receipt_key)
        {
            panic_with_error!(
                &env,
                BankError::DuplicateTransfer
            );
        }

        // ---------------------------------------------
        // DAILY TRANSFER LIMIT
        // ---------------------------------------------

        let timestamp =
            env.ledger().timestamp();

        let day =
            timestamp / 86_400;

        let daily_key =
            DataKey::DailySpent(
                from.clone(),
                day
            );

        let already_spent: i128 = env
            .storage()
            .persistent()
            .get(&daily_key)
            .unwrap_or(0);

        let daily_limit: i128 = env
            .storage()
            .instance()
            .get(&DataKey::DailyLimit)
            .unwrap();

        let new_total = already_spent
            .checked_add(amount)
            .unwrap_or_else(|| {
                panic_with_error!(
                    &env,
                    BankError::DailyLimitExceeded
                )
            });

        if new_total > daily_limit {
            panic_with_error!(
                &env,
                BankError::DailyLimitExceeded
            );
        }

        // ---------------------------------------------
        // STELLAR TOKEN TRANSFER
        // ---------------------------------------------

        let token_address: Address = env
            .storage()
            .instance()
            .get(&DataKey::Token)
            .unwrap();

        let token_client =
            token::Client::new(
                &env,
                &token_address
            );

        token_client.transfer(
            &from,
            &to,
            &amount
        );

        // ---------------------------------------------
        // UPDATE DAILY SPENDING
        // ---------------------------------------------

        env.storage()
            .persistent()
            .set(
                &daily_key,
                &new_total
            );

        // ---------------------------------------------
        // CREATE BLOCKCHAIN RECEIPT
        // ---------------------------------------------

        let receipt =
            TransferReceipt {
                request_id:
                    request_id.clone(),

                from,
                to,
                amount,
                timestamp,
            };

        env.storage()
            .persistent()
            .set(
                &receipt_key,
                &receipt
            );

        receipt
    }

    // -------------------------------------------------
    // GET TRANSACTION RECEIPT
    // -------------------------------------------------

    pub fn receipt(
        env: Env,
        request_id: BytesN<32>,
    ) -> Option<TransferReceipt> {
        env.storage()
            .persistent()
            .get(
                &DataKey::Receipt(
                    request_id
                )
            )
    }

    // -------------------------------------------------
    // CHECK KYC
    // -------------------------------------------------

    pub fn is_verified(
        env: Env,
        account: Address,
    ) -> bool {
        env.storage()
            .persistent()
            .get(
                &DataKey::Kyc(account)
            )
            .unwrap_or(false)
    }

    // -------------------------------------------------
    // CHECK DAILY SPENDING
    // -------------------------------------------------

    pub fn spent_today(
        env: Env,
        account: Address,
    ) -> i128 {
        let day =
            env.ledger().timestamp()
            / 86_400;

        env.storage()
            .persistent()
            .get(
                &DataKey::DailySpent(
                    account,
                    day
                )
            )
            .unwrap_or(0)
    }

    // -------------------------------------------------
    // GET DAILY LIMIT
    // -------------------------------------------------

    pub fn get_daily_limit(
        env: Env
    ) -> i128 {
        Self::require_initialized(&env);

        env.storage()
            .instance()
            .get(&DataKey::DailyLimit)
            .unwrap()
    }

    // -------------------------------------------------
    // INTERNAL SECURITY CHECK
    // -------------------------------------------------

    fn require_initialized(
        env: &Env
    ) {
        let initialized: bool = env
            .storage()
            .instance()
            .get(&DataKey::Initialized)
            .unwrap_or(false);

        if !initialized {
            panic_with_error!(
                env,
                BankError::NotInitialized
            );
        }
    }
}

mod test;