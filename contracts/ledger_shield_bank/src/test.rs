#![cfg(test)]

extern crate std;

use crate::{
    LedgerShieldBank,
    LedgerShieldBankClient,
};

use soroban_sdk::{
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    Address,
    BytesN,
    Env,
};

fn request_id(env: &Env, value: u8) -> BytesN<32> {
    BytesN::from_array(env, &[value; 32])
}

fn setup() -> (
    Env,
    Address,
    Address,
    Address,
    Address,
    Address,
) {
    let env = Env::default();

    // Allows tests to focus on the contract rules instead
    // of manually creating signatures for every test call.
    env.mock_all_auths();

    let issuer = Address::generate(&env);
    let bank_admin = Address::generate(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);

    // Deploy a Stellar Asset Contract for testing.
    let sac = env.register_stellar_asset_contract_v2(
        issuer.clone(),
    );

    let token_address = sac.address();

    let contract_address = env.register(
        LedgerShieldBank,
        (
            &bank_admin,
            &token_address,
            &500_i128,
        ),
    );

    let bank =
        LedgerShieldBankClient::new(&env, &contract_address);

    bank.set_kyc(
        &bank_admin,
        &alice,
        &true,
    );

    bank.set_kyc(
        &bank_admin,
        &bob,
        &true,
    );

    let asset_admin =
        StellarAssetClient::new(&env, &token_address);

    // Give Alice funds for the demo.
    asset_admin.mint(
        &alice,
        &1_000_i128,
    );

    (
        env,
        contract_address,
        token_address,
        bank_admin,
        alice,
        bob,
    )
}


// TEST 1
// Happy path:
// verified customer sends funds successfully.
#[test]
fn happy_path_secure_transfer() {
    let (
        env,
        contract_address,
        token_address,
        _bank_admin,
        alice,
        bob,
    ) = setup();

    let bank =
        LedgerShieldBankClient::new(&env, &contract_address);

    let token =
        TokenClient::new(&env, &token_address);

    let id = request_id(&env, 1);

    let receipt = bank.secure_transfer(
        &alice,
        &bob,
        &100_i128,
        &id,
    );

    assert_eq!(receipt.amount, 100_i128);
    assert_eq!(receipt.from, alice.clone());
    assert_eq!(receipt.to, bob.clone());

    assert_eq!(token.balance(&alice), 900_i128);
    assert_eq!(token.balance(&bob), 100_i128);
}


// TEST 2
// Edge case:
// transfer to an address that has not completed KYC.
#[test]
#[should_panic]
fn rejects_unverified_recipient() {
    let (
        env,
        contract_address,
        _token_address,
        _bank_admin,
        alice,
        _bob,
    ) = setup();

    let unverified =
        Address::generate(&env);

    let bank =
        LedgerShieldBankClient::new(&env, &contract_address);

    bank.secure_transfer(
        &alice,
        &unverified,
        &100_i128,
        &request_id(&env, 2),
    );
}


// TEST 3
// State verification:
// confirms Soroban storage reflects the transfer.
#[test]
fn stores_correct_transfer_state() {
    let (
        env,
        contract_address,
        _token_address,
        _bank_admin,
        alice,
        bob,
    ) = setup();

    let bank =
        LedgerShieldBankClient::new(&env, &contract_address);

    let id = request_id(&env, 3);

    bank.secure_transfer(
        &alice,
        &bob,
        &150_i128,
        &id,
    );

    let stored =
        bank.receipt(&id).unwrap();

    assert_eq!(stored.amount, 150_i128);
    assert_eq!(stored.from, alice.clone());
    assert_eq!(stored.to, bob);

    assert_eq!(
        bank.spent_today(&alice),
        150_i128
    );
}


// TEST 4
// Security:
// prevents backend retries or replaying the same
// logical payment request.
#[test]
#[should_panic]
fn rejects_duplicate_request_id() {
    let (
        env,
        contract_address,
        _token_address,
        _bank_admin,
        alice,
        bob,
    ) = setup();

    let bank =
        LedgerShieldBankClient::new(&env, &contract_address);

    let id = request_id(&env, 4);

    bank.secure_transfer(
        &alice,
        &bob,
        &100_i128,
        &id,
    );

    bank.secure_transfer(
        &alice,
        &bob,
        &100_i128,
        &id,
    );
}


// TEST 5
// Risk control:
// customer's daily transfer limit cannot be bypassed.
#[test]
#[should_panic]
fn rejects_daily_limit_exceeded() {
    let (
        env,
        contract_address,
        _token_address,
        _bank_admin,
        alice,
        bob,
    ) = setup();

    let bank =
        LedgerShieldBankClient::new(&env, &contract_address);

    bank.secure_transfer(
        &alice,
        &bob,
        &400_i128,
        &request_id(&env, 5),
    );

    // Daily limit is 500.
    // 400 + 150 = 550, therefore this must fail.
    bank.secure_transfer(
        &alice,
        &bob,
        &150_i128,
        &request_id(&env, 6),
    );
}