use soroban_sdk::testutils::{Address as _, BytesN as _, Ledger as _};
use soroban_sdk::{token, Address, BytesN, Env, String};

#[test]
fn test_escrowed_usdc_task_with_multi_oracle_quorum() {
    let e = Env::default();
    e.mock_all_auths_allowing_non_root_auth();

    let admin = Address::generate(&e);
    let sponsor = Address::generate(&e);
    let oracle1 = Address::generate(&e);
    let oracle2 = Address::generate(&e);
    let user1 = Address::generate(&e);

    // Deploy a Stellar Asset Contract (simulating USDC SAC)
    let sac = e.register_stellar_asset_contract_v2(admin.clone());
    let usdc_id = sac.address();
    let usdc_admin = token::StellarAssetClient::new(&e, &usdc_id);
    let usdc = token::Client::new(&e, &usdc_id);
    usdc_admin.mint(&sponsor, &1000);

    // Deploy EcoTask contracts
    let eco_id = e.register(eco_token::TokenContract, ());
    let eco_client = eco_token::TokenContractClient::new(&e, &eco_id);
    eco_client.initialize(
        &admin,
        &String::from_str(&e, "ECO"),
        &String::from_str(&e, "ECO"),
        &7,
    );

    let reg_id = e.register(task_registry::RegistryContract, ());
    let reg_client = task_registry::RegistryContractClient::new(&e, &reg_id);
    reg_client.initialize(&admin);
    reg_client.add_sponsor(&admin, &sponsor);
    reg_client.set_escrow_token(&admin, &usdc_id);

    let engine_id = e.register(reward_engine::RewardEngine, ());
    let engine_client = reward_engine::RewardEngineClient::new(&e, &engine_id);
    reg_client.add_sponsor(&admin, &engine_id);
    reg_client.set_reward_engine(&admin, &engine_id);

    engine_client.initialize(&admin, &eco_id, &reg_id, &oracle1);
    engine_client.add_oracle(&admin, &oracle2);
    engine_client.set_approval_quorum(&admin, &2);
    eco_client.set_minter(&admin, &engine_id);

    // Sponsor locks 2 * 500 = 1000 USDC in escrow
    let task_id = reg_client.create_escrowed_task(
        &sponsor,
        &String::from_str(&e, "mangrove-planting"),
        &BytesN::<32>::random(&e),
        &500,
        &2,
        &(e.ledger().timestamp() + 10_000),
    );
    assert_eq!(usdc.balance(&sponsor), 0);
    assert_eq!(usdc.balance(&reg_id), 1000);
    assert_eq!(reg_client.escrow_balance(&task_id), 1000);

    // Oracle 1 submits and attests (1 of 2 — no payout yet)
    engine_client.submit_proof(
        &oracle1,
        &user1,
        &task_id,
        &String::from_str(
            &e,
            "bafybeigdyrzt5sfp7udm7hu76uh7y26nf3efuylqabf3oclgtqy55fbzdi",
        ),
    );
    engine_client.attest_proof(&oracle1, &user1, &task_id, &500);
    assert_eq!(engine_client.attestation_count(&task_id, &user1), 1);
    assert_eq!(usdc.balance(&user1), 0);

    // Oracle 2 attests (2 of 2 — quorum met, escrowed USDC released)
    engine_client.attest_proof(&oracle2, &user1, &task_id, &500);
    assert_eq!(usdc.balance(&user1), 500);
    assert_eq!(reg_client.escrow_balance(&task_id), 500);
    assert_eq!(eco_client.total_supply(), 0);

    // Sponsor cancels task -> remaining 500 USDC refunded
    reg_client.cancel_task(&sponsor, &task_id);
    assert_eq!(usdc.balance(&sponsor), 500);
    assert_eq!(reg_client.escrow_balance(&task_id), 0);
}

#[test]
fn test_escrowed_task_expiry_refunds_sponsor() {
    let e = Env::default();
    e.mock_all_auths_allowing_non_root_auth();

    let admin = Address::generate(&e);
    let sponsor = Address::generate(&e);

    let sac = e.register_stellar_asset_contract_v2(admin.clone());
    let usdc_id = sac.address();
    token::StellarAssetClient::new(&e, &usdc_id).mint(&sponsor, &600);
    let usdc = token::Client::new(&e, &usdc_id);

    let reg_id = e.register(task_registry::RegistryContract, ());
    let reg_client = task_registry::RegistryContractClient::new(&e, &reg_id);
    reg_client.initialize(&admin);
    reg_client.add_sponsor(&admin, &sponsor);
    reg_client.set_escrow_token(&admin, &usdc_id);

    let expiry = e.ledger().timestamp() + 100;
    let task_id = reg_client.create_escrowed_task(
        &sponsor,
        &String::from_str(&e, "beach-cleanup"),
        &BytesN::<32>::random(&e),
        &300,
        &2,
        &expiry,
    );
    assert_eq!(usdc.balance(&sponsor), 0);

    e.ledger().set_timestamp(expiry + 1);
    reg_client.expire_task_permissionless(&task_id);

    assert_eq!(reg_client.escrow_balance(&task_id), 0);
    assert_eq!(usdc.balance(&sponsor), 600);
}
