use {
    litesvm::{error::LiteSVMError, LiteSVM},
    solana_address::{address, Address},
    solana_keypair::Keypair,
    solana_loader_v3_interface::get_program_data_address,
    solana_message::Message,
    solana_program_pack::Pack,
    solana_sdk_ids::{bpf_loader, bpf_loader_upgradeable},
    solana_signer::Signer,
    solana_system_interface::instruction::transfer,
    solana_transaction::Transaction,
    spl_token_interface::state::Mint,
};

#[test]
fn failed_add_program_changes_nothing() {
    let new_program = Address::new_unique();
    let existing_program = spl_token_interface::id();
    for loader_id in [bpf_loader_upgradeable::id(), bpf_loader::id()] {
        for program_id in [new_program, existing_program] {
            let mut svm = LiteSVM::new();
            let programdata_address = get_program_data_address(&program_id);
            let program = svm.get_account(&program_id);
            let programdata = svm.get_account(&programdata_address);

            let result = svm.add_program_with_loader(program_id, b"not an ELF file", loader_id);
            assert!(matches!(result, Err(LiteSVMError::ProgramLoad(_))));

            assert_eq!(svm.get_account(&program_id), program);
            assert_eq!(svm.get_account(&programdata_address), programdata);
            // The airdrop reloads the program, so it panics if the broken one was left behind.
            svm.airdrop(&program_id, 1_000_000_000).unwrap();
        }
    }
}

#[test]
fn transfer_to_unchanged_program_does_not_reload() {
    let mut feature_set = LiteSVM::mainnet_feature_set();
    feature_set.activate(&agave_feature_set::disable_sbpf_v0_execution::id(), 0);
    feature_set.deactivate(&agave_feature_set::reenable_sbpf_v0_execution::id());

    let mut svm = LiteSVM::new().with_feature_set(feature_set).with_builtins();
    let payer = Keypair::new();
    svm.airdrop(&payer.pubkey(), 1_000_000_000).unwrap();

    // Bundled v0 programs: SPL Token uses loader-v2 and Token-2022 loader-v3.
    let token_2022 = address!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
    for recipients in [
        vec![spl_token_interface::id()],
        vec![token_2022],
        vec![token_2022, get_program_data_address(&token_2022)],
    ] {
        let payer_before = svm.get_balance(&payer.pubkey()).unwrap();
        let balances = |svm: &LiteSVM| -> Vec<u64> {
            let balance = |address| svm.get_balance(address).unwrap();
            recipients.iter().map(balance).collect()
        };
        let mut expected = balances(&svm);
        expected.iter_mut().for_each(|balance| *balance += 1);
        let instructions: Vec<_> = recipients
            .iter()
            .map(|recipient| transfer(&payer.pubkey(), recipient, 1))
            .collect();
        let tx = Transaction::new(
            &[&payer],
            Message::new(&instructions, Some(&payer.pubkey())),
            svm.latest_blockhash(),
        );
        let sig = tx.signatures[0];
        assert!(svm.simulate_transaction(tx.clone()).is_ok());

        svm.send_transaction(tx).unwrap();

        let spent = 5_000 + recipients.len() as u64;
        assert_eq!(svm.get_balance(&payer.pubkey()), Some(payer_before - spent));
        assert_eq!(balances(&svm), expected);
        assert!(matches!(svm.get_transaction(&sig), Some(Ok(_))));
    }

    // SPL Token still runs afterwards using its cached executable.
    let mint = Keypair::new();
    let mint_len = Mint::LEN;
    let create_ix = solana_system_interface::instruction::create_account(
        &payer.pubkey(),
        &mint.pubkey(),
        svm.minimum_balance_for_rent_exemption(mint_len),
        mint_len as u64,
        &spl_token_interface::id(),
    );
    let init_ix = spl_token_interface::instruction::initialize_mint2(
        &spl_token_interface::id(),
        &mint.pubkey(),
        &payer.pubkey(),
        None,
        6,
    )
    .unwrap();
    let tx = Transaction::new_signed_with_payer(
        &[create_ix, init_ix],
        Some(&payer.pubkey()),
        &[&payer, &mint],
        svm.latest_blockhash(),
    );
    svm.send_transaction(tx).unwrap();
    let mint_state = Mint::unpack(&svm.get_account(&mint.pubkey()).unwrap().data).unwrap();
    assert_eq!(mint_state.decimals, 6);
    assert_eq!(mint_state.mint_authority, Some(payer.pubkey()).into());
}
