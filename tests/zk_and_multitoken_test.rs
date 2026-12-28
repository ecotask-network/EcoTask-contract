use soroban_sdk::testutils::{Address as _, BytesN as _};
use soroban_sdk::{contract, contractimpl, token, Address, Bytes, BytesN, Env, String};

#[contract]
pub struct MockZkVerifier;

#[contractimpl]
impl MockZkVerifier {
    /// Returns true when the proof is non-empty and its first byte is 1.
    pub fn verify(_e: Env, proof: Bytes, _public_inputs: Bytes) -> bool {
        !proof.is_empty() && proof.get(0) == Some(1)
    }
}

#[test]
fn test_multi_stablecoin_escrow_and_zk_proof_submission() {
    let e = Env::default();
    e.mock_all_auths_allowing_non_root_auth();

    let admin = Address::generate(&e);
    let sponsor = Address::generate(&e);
    let oracle = Address::generate(&e);
    let worker_usdc = Address::generate(&e);
    let worker_eurc = Address::generate(&e);

    // Deploy two distinct SAC stablecoins: USDC and EURC
    let usdc_sac = e.register_stellar_asset_contract_v2(admin.clone());
    let usdc_id = usdc_sac.address();
    let usdc = token::Client::new(&e, &usdc_id);
    token::StellarAssetClient::new(&e, &usdc_id).mint(&sponsor, &500);

    let eurc_sac = e.register_stellar_asset_contract_v2(admin.clone());
    let eurc_id = eurc_sac.address();
    let eurc = token::Client::new(&e, &eurc_id);
    token::StellarAssetClient::new(&e, &eurc_id).mint(&sponsor, &800);

    // Deploy EcoTask contracts + mock ZK verifier
    let eco_id = e.register(eco_token::TokenContract, ());
    eco_token::TokenContractClient::new(&e, &eco_id).initialize(
        &admin,
        &String::from_str(&e, "ECO"),
        &String::from_str(&e, "ECO"),
        &7,
    );

    let reg_id = e.register(task_registry::RegistryContract, ());
    let reg_client = task_registry::RegistryContractClient::new(&e, &reg_id);
    reg_client.initialize(&admin);
    reg_client.add_sponsor(&admin, &sponsor);
    reg_client.add_escrow_token(&admin, &usdc_id);
    reg_client.add_escrow_token(&admin, &eurc_id);
    assert!(reg_client.is_escrow_token_allowed(&usdc_id));
    assert!(reg_client.is_escrow_token_allowed(&eurc_id));

    let engine_id = e.register(reward_engine::RewardEngine, ());
    let engine_client = reward_engine::RewardEngineClient::new(&e, &engine_id);
    reg_client.add_sponsor(&admin, &engine_id);
    reg_client.set_reward_engine(&admin, &engine_id);

    let verifier_id = e.register(MockZkVerifier, ());
    engine_client.initialize(&admin, &eco_id, &reg_id, &oracle);
    engine_client.set_zk_verifier(&admin, &verifier_id);
    assert_eq!(engine_client.zk_verifier(), Some(verifier_id.clone()));

    // Task 0 funded in USDC (1 * 500)
    let expiry = e.ledger().timestamp() + 10_000;
    let task_usdc = reg_client.create_escrowed_task_with_token(
        &sponsor,
        &usdc_id,
        &String::from_str(&e, "tree-planting"),
        &BytesN::<32>::random(&e),
        &500,
        &1,
        &expiry,
    );
    // Task 1 funded in EURC (2 * 400)
    let task_eurc = reg_client.create_escrowed_task_with_token(
        &sponsor,
        &eurc_id,
        &String::from_str(&e, "waste-collection"),
        &BytesN::<32>::random(&e),
        &400,
        &2,
        &expiry,
    );
    assert_eq!(
        reg_client.task_escrow_token(&task_usdc),
        Some(usdc_id.clone())
    );
    assert_eq!(
        reg_client.task_escrow_token(&task_eurc),
        Some(eurc_id.clone())
    );

    // Submit ZK geofence proof for USDC task and pay out
    let valid_proof = Bytes::from_slice(&e, &[1, 2, 3, 4]);
    let public_inputs = Bytes::from_slice(&e, &[9, 9, 9, 9]);
    engine_client.submit_zk_proof(
        &oracle,
        &worker_usdc,
        &task_usdc,
        &String::from_str(
            &e,
            "bafybeigdyrzt5sfp7udm7hu76uh7y26nf3efuylqabf3oclgtqy55fbzdi",
        ),
        &valid_proof,
        &public_inputs,
    );
    engine_client.attest_proof(&oracle, &worker_usdc, &task_usdc, &500);
    assert_eq!(usdc.balance(&worker_usdc), 500);
    assert_eq!(eurc.balance(&worker_usdc), 0);

    // Submit ZK proof for EURC task, pay one slot, cancel & refund the remaining slot
    engine_client.submit_zk_proof(
        &oracle,
        &worker_eurc,
        &task_eurc,
        &String::from_str(
            &e,
            "bafybeihkoviema7g3gxyt6la7vd5ho32ictqbilu3ezlo3x2a3l4x6z7hi",
        ),
        &valid_proof,
        &public_inputs,
    );
    engine_client.attest_proof(&oracle, &worker_eurc, &task_eurc, &400);
    assert_eq!(eurc.balance(&worker_eurc), 400);

    reg_client.cancel_task(&sponsor, &task_eurc);
    assert_eq!(eurc.balance(&sponsor), 400);
    assert_eq!(reg_client.escrow_balance(&task_eurc), 0);
}

#[test]
#[should_panic(expected = "engine: invalid zk proof")]
fn test_zk_proof_rejection() {
    let e = Env::default();
    e.mock_all_auths_allowing_non_root_auth();

    let admin = Address::generate(&e);
    let oracle = Address::generate(&e);
    let user = Address::generate(&e);

    let eco_id = e.register(eco_token::TokenContract, ());
    let reg_id = e.register(task_registry::RegistryContract, ());
    let engine_id = e.register(reward_engine::RewardEngine, ());
    let verifier_id = e.register(MockZkVerifier, ());

    let engine_client = reward_engine::RewardEngineClient::new(&e, &engine_id);
    engine_client.initialize(&admin, &eco_id, &reg_id, &oracle);
    engine_client.set_zk_verifier(&admin, &verifier_id);

    let invalid_proof = Bytes::from_slice(&e, &[0, 2, 3, 4]);
    let public_inputs = Bytes::from_slice(&e, &[9, 9, 9, 9]);
    engine_client.submit_zk_proof(
        &oracle,
        &user,
        &0,
        &String::from_str(
            &e,
            "bafybeigdyrzt5sfp7udm7hu76uh7y26nf3efuylqabf3oclgtqy55fbzdi",
        ),
        &invalid_proof,
        &public_inputs,
    );
}
