# EcoTask ZK Geofence Circuit (Noir)

Privacy-preserving proof-of-location circuit for `reward-engine::submit_zk_proof`.

## What It Proves
Without revealing the worker's exact GPS coordinates or capture timestamp:
1. `(worker_lat - center_lat)^2 + (worker_lng - center_lng)^2 <= max_dist_sq` (squared distance in micro-degrees)
2. `window_start <= captured_at <= window_end`

Coordinates are encoded as unsigned micro-degrees with a positive offset:
- `lat_u = round((lat + 90.0) * 1_000_000)` (`0 ..= 180_000_000`)
- `lng_u = round((lng + 180.0) * 1_000_000)` (`0 ..= 360_000_000`)

## Run & Verify Locally

```bash
nargo test
nargo compile
nargo execute
```

To generate and verify a Barretenberg proof (requires an AVX2-capable CPU):

```bash
bb write_vk -b target/ecotask_geofence.json -o target/vk
bb prove -b target/ecotask_geofence.json -w target/ecotask_geofence.gz -k target/vk -o target/proof
bb verify -k target/vk -p target/proof
```

Once your Soroban verifier contract is deployed with the verification key (`target/vk`), register it on `reward-engine`:

```bash
stellar contract invoke --id <REWARD_ENGINE_ID> --source ecotask-admin --network testnet \
  -- set_zk_verifier --caller <ADMIN_ADDR> --verifier <VERIFIER_CONTRACT_ID>
```
