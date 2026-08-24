// README.md
# LedgerShield Bank

A security-first digital banking prototype that uses Stellar and
Soroban to enforce verified USDC transfers, transaction limits,
duplicate-payment protection, and verifiable transaction receipts.

## Problem

A freelance developer or small online merchant in Nueva Ecija,
Philippines, receiving and sending digital payments must trust a
bank or payment application's internal database to correctly record
transfers, making disputed transactions, compromised administrator
accounts, duplicated payments, and manipulated transaction records
costly and difficult to independently verify.

## Solution

LedgerShield Bank lets a verified customer send USDC through a
familiar banking dashboard while a Soroban smart contract checks
sender authorization, KYC status, duplicate transaction IDs, and
transfer limits before invoking the Stellar Asset Contract to move
funds.

## Timeline

### Day 1
- Soroban contract
- Stellar testnet setup
- Test asset
- Wallet integration

### Day 2
- Authentication
- Customer dashboard
- Send Money screen

### Day 3
- Stellar transaction integration
- Transaction history
- Blockchain receipt viewer

### Day 4
- Security Center
- KYC approval demo
- Transfer limits
- Error handling

### Day 5
- Testing
- Demo accounts
- UI polish
- Hackathon presentation

## Stellar Features Used

- Stellar assets / USDC
- Stellar Asset Contract
- Soroban smart contracts
- Address authorization
- Trustlines
- Compliance-ready asset controls

## Vision

LedgerShield demonstrates how blockchain can strengthen conventional
digital banking without forcing customers to understand cryptocurrency.

Customers interact with a familiar banking interface while Stellar
provides settlement and Soroban acts as an independent financial
policy enforcement layer.

## Purpose

The project's purpose is to demonstrate that critical financial rules
can be moved outside a bank application's mutable database.

A compromised frontend or backend should not automatically give an
attacker the ability to bypass the smart contract's transfer rules.

## MVP Security Rules

A payment succeeds only when:

1. The sender authorizes the transaction.
2. The sender is KYC approved.
3. The recipient is KYC approved.
4. The amount is positive.
5. The daily transfer limit is not exceeded.
6. The request ID has never been processed.
7. The Stellar Asset Contract successfully transfers the asset.

## Prerequisites

Install:

- Rust
- rustup
- Stellar CLI
- wasm32v1-none Rust target

Confirm the CLI installation:

```bash
stellar --version