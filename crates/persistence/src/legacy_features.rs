use {
    crate::{types::LiteSvmState, PersistenceError},
    solana_account::ReadableAccount,
    solana_address::Address,
};

const LEGACY_FEATURE_IDS: &[(Address, Address)] = &[
    (
        Address::from_str_const("HTW2pSyErTj4BV6KBM9NZ9VBUJVxt7sacNWcf76wtzb3"),
        agave_feature_set::blake3_syscall_enabled::ID,
    ),
    (
        Address::from_str_const("zk1snxsc6Fh3wsGNbbHAJNHiJoYgF29mMnTSusGx5EJ"),
        agave_feature_set::zk_token_sdk_enabled::ID,
    ),
    (
        Address::from_str_const("8aXvSuopd1PUj7UhehfXJRg6619RHp8ZvwTyyJHdUYsj"),
        agave_feature_set::libsecp256k1_fail_on_bad_count::ID,
    ),
    (
        Address::from_str_const("expH2ppKPW2ANEdEmAjfhSEcnBQJfmoX4FjuNpe9ttg"),
        agave_feature_set::enable_big_mod_exp_syscall::ID,
    ),
    (
        Address::from_str_const("5TuppMutoyzhUSfuYdhgzD47F92GL1g89KpCZQKqedxP"),
        agave_feature_set::remaining_compute_units_syscall_enabled::ID,
    ),
    (
        Address::from_str_const("chaie9S2zVfuxJKNRGkyTDokLwWxx6kD2ZLsqQHaDD8"),
        agave_feature_set::chained_merkle_conflict_duplicate_proofs::ID,
    ),
    (
        Address::from_str_const("51VCKU5eV6mcTc9q9ArfWELU2CqDoi13hdAjr6fHMdtv"),
        agave_feature_set::verify_retransmitter_signature::ID,
    ),
    (
        Address::from_str_const("RfEcA95xnhuwooVAhUUksEJLZBF7xKCLuqrJoqk4Zph"),
        agave_feature_set::vote_only_retransmitter_signed_fec_sets::ID,
    ),
    (
        Address::from_str_const("depVvnQ2UysGrhwdiwU42tCadZL8GcBb1i2GYhMopQv"),
        agave_feature_set::deprecate_legacy_vote_ixs::ID,
    ),
    (
        Address::from_str_const("6TkHkRmP7JZy1fdM6fg5uXn76wChQBWGokHBJzrLB3mj"),
        agave_feature_set::raise_cpi_nesting_limit_to_8::ID,
    ),
    (
        Address::from_str_const("rntD7invRBswCAdKtRsh1G4psKjrPdS3BKqtnA78C7N"),
        agave_feature_set::set_lamports_per_byte_to_1322::ID,
    ),
    (
        Address::from_str_const("rntTjNZ9boq8owDxjGVFHPfWNQPDaKiM5JcjxmDGg47"),
        agave_feature_set::set_lamports_per_byte_to_696::ID,
    ),
    (
        Address::from_str_const("B1ockRevenueSharing111111111111111111111111"),
        agave_feature_set::block_revenue_sharing::ID,
    ),
    (
        Address::from_str_const("rnt8ZQpz2HYhX3DkYBDGjJS1a36mYq69oXka7JrhEdi"),
        agave_feature_set::set_lamports_per_byte_to_6960::ID,
    ),
    (
        Address::from_str_const("FLHoAWBDjNh6zwmJ5i1NKK4KyD8otAiv7XxvmnFnVnKH"),
        agave_feature_set::alpenglow_fast_leader_handover::ID,
    ),
    (
        Address::from_str_const("FEEXbxUuKobtrt1qNK5pjtzbPQhsppBTrNNG74xu4mai"),
        agave_feature_set::relax_fee_payer_constraint::ID,
    ),
    (
        Address::from_str_const("55oikhjJ2LUi1xdgJ17ueRyHFURZEw32asT3iAKfh7gg"),
        agave_feature_set::double_disinflation_rate::ID,
    ),
    (
        Address::from_str_const("EBq48m8irRKuE7ZnMTLvLg2UuGSqhe8s8oMqnmja1fJw"),
        agave_feature_set::enable_big_mod_exp_syscall::ID,
    ),
    (
        Address::from_str_const("a1penGLz8Vm2QHYB3JPefBiU4BY3Z6JkW2k3Scw5GWP"),
        agave_feature_set::alpenglow::ID,
    ),
    (
        Address::from_str_const("Ftxb3ZKq7aNqgxDBbP7EonvR2RszZk9ctjdsTX38kQaz"),
        agave_feature_set::set_lamports_per_byte_to_2575::ID,
    ),
    (
        Address::from_str_const("GsUBNYNDPdMLHPD37TToHzrzcNcjpC9w5n1EcJk5iTaM"),
        agave_feature_set::set_lamports_per_byte_to_1322::ID,
    ),
    (
        Address::from_str_const("mZdnRh9T2EbDNvqKjkCR3bvo5c816tJaojtE9Xs7iuY"),
        agave_feature_set::set_lamports_per_byte_to_696::ID,
    ),
    (
        Address::from_str_const("5AqsUgSb6cgLizSaNiFn3o9XB7VUtKDtDZfcKEjEDmni"),
        agave_feature_set::set_lamports_per_byte_to_6960::ID,
    ),
    // V1 snapshots used Agave 3.1.11, 4.0.0 and 4.1.2.
    (
        Address::from_str_const("6f2qai82RU7Dutj1WJfRzLJKYA36QWvTa89CR1imgj7N"),
        agave_feature_set::account_data_direct_mapping::ID,
    ),
    (
        Address::from_str_const("2aQJYqER2aKyb3cZw22v4SL2xMX7vwXBRWfvS4pTrtED"),
        agave_feature_set::enable_loader_v4::ID,
    ),
    (
        Address::from_str_const("BUwGLeF3Lxyfv1J1wY8biFHBB2hrk2QhbNftQf3VV3cC"),
        agave_feature_set::enable_sbpf_v3_deployment_and_execution::ID,
    ),
    (
        Address::from_str_const("2oMRZEDWT2tqtYMofhmmfQ8SsjqUFzT6sYXppQDavxwz"),
        agave_feature_set::enable_extend_program_checked::ID,
    ),
    (
        Address::from_str_const("mustRekeyVm2QHYB3JPefBiU4BY3Z6JkW2k3Scw5GWP"),
        agave_feature_set::alpenglow::ID,
    ),
    (
        Address::from_str_const("zkesAyFB19sTkX8i9ReoKaMNDA4YNTPYJpZKPDt7FMW"),
        agave_feature_set::reenable_zk_elgamal_proof_program::ID,
    ),
    (
        Address::from_str_const("shredXP8xLjJWp1AWh3gAFsFn4GSH1vohhCMDHw5koU"),
        agave_feature_set::discard_unexpected_data_complete_shreds::ID,
    ),
    (
        Address::from_str_const("dcomRRWHXP1FVWPqi9Mm4oxJhF4ehC795SvAtUdA9os"),
        agave_feature_set::discard_unexpected_data_complete_shreds::ID,
    ),
    (
        Address::from_str_const("2uxQgtKa2ECHGs67Zdj7dgmzn2w9HiqhdcedwCWfYzzq"),
        agave_feature_set::bls_pubkey_management_in_vote_account::ID,
    ),
    (
        Address::from_str_const("CommissionRate1nBasisPoints1111111111111111"),
        agave_feature_set::commission_rate_in_basis_points::ID,
    ),
    (
        Address::from_str_const("CustomCommissionCo11ector111111111111111111"),
        agave_feature_set::custom_commission_collector::ID,
    ),
    (
        Address::from_str_const("DEJmsCntuYqbXtL5z5TxbaxJXFUJAFjf7TqWSF7YWjQg"),
        agave_feature_set::relax_post_exec_min_balance_check::ID,
    ),
    (
        Address::from_str_const("txv1hPU76QFBVeq3942jJ65e9Em2xbdbCJrzX8sM4U4"),
        agave_feature_set::enable_tx_v1::ID,
    ),
];

pub(crate) fn migrate(state: &mut LiteSvmState) -> Result<(), PersistenceError> {
    let features = &mut state.feature_set;
    for &(old, current) in LEGACY_FEATURE_IDS {
        if let Some(index) = features.active.iter().position(|gate| gate.address == old) {
            if let Some(existing) = features.active.iter().find(|gate| gate.address == current) {
                if existing.slot != features.active[index].slot {
                    return Err(PersistenceError::FeatureAddressConflict(current));
                }
                features.active.swap_remove(index);
            } else {
                features.active[index].address = current;
            }
            features.inactive.retain(|id| *id != current);
        } else if let Some(index) = features.inactive.iter().position(|id| *id == old) {
            if features.active.iter().any(|gate| gate.address == current) {
                features.inactive.swap_remove(index);
            } else {
                features.inactive[index] = current;
            }
        }
    }
    for index in 0..state.accounts.len() {
        let entry = &state.accounts[index];
        if !solana_sdk_ids::feature::check_id(entry.account.owner()) {
            continue;
        }
        if let Some(&(_, current)) = LEGACY_FEATURE_IDS
            .iter()
            .find(|(old, _)| *old == entry.address)
        {
            if state.accounts.iter().any(|entry| entry.address == current) {
                return Err(PersistenceError::FeatureAddressConflict(current));
            }
            state.accounts[index].address = current;
        }
    }
    Ok(())
}

#[test]
fn legacy_ids_are_unique_and_map_directly_to_current_ids() {
    let legacy: std::collections::HashSet<_> =
        LEGACY_FEATURE_IDS.iter().map(|&(old, _)| old).collect();
    assert_eq!(legacy.len(), LEGACY_FEATURE_IDS.len());
    for &(_, current) in LEGACY_FEATURE_IDS {
        assert!(!legacy.contains(&current), "{current} is also a legacy ID");
    }
}
