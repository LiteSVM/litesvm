use {
    litesvm::LiteSVM,
    solana_account::Account,
    solana_address::{address, Address},
    solana_clock::Clock,
    solana_instruction::{account_meta::AccountMeta, Instruction},
    solana_instruction_error::InstructionError,
    solana_keypair::Keypair,
    solana_loader_v3_interface::{
        get_program_data_address,
        instruction::{extend_program, upgrade, UpgradeableLoaderInstruction},
        state::UpgradeableLoaderState,
    },
    solana_message::Message,
    solana_native_token::LAMPORTS_PER_SOL,
    solana_sdk_ids::bpf_loader_upgradeable,
    solana_signer::Signer,
    solana_system_interface::instruction::transfer,
    solana_transaction::Transaction,
    solana_transaction_error::TransactionError,
    std::path::PathBuf,
    wincode::{Deserialize, Serialize},
};

fn read_counter_program() -> Vec<u8> {
    let mut so_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    so_path.push("test_programs/target/deploy/counter.so");
    std::fs::read(so_path).unwrap()
}

fn set_program_upgrade_authority(
    svm: &mut LiteSVM,
    program_id: Address,
    authority: Address,
) -> Address {
    let programdata_address = get_program_data_address(&program_id);
    let mut programdata_account = svm.get_account(&programdata_address).unwrap();
    let metadata_len = UpgradeableLoaderState::size_of_programdata_metadata();
    let metadata =
        UpgradeableLoaderState::deserialize(&programdata_account.data[..metadata_len]).unwrap();
    let slot = match metadata {
        UpgradeableLoaderState::ProgramData { slot, .. } => slot,
        other => panic!("expected ProgramData account, got {other:?}"),
    };

    let mut data = UpgradeableLoaderState::serialize(&UpgradeableLoaderState::ProgramData {
        slot,
        upgrade_authority_address: Some(authority),
    })
    .unwrap();
    data.extend_from_slice(&programdata_account.data[metadata_len..]);
    programdata_account.data = data;

    svm.set_account(programdata_address, programdata_account)
        .unwrap();
    programdata_address
}

fn invoke_counter(
    svm: &mut LiteSVM,
    program_id: Address,
    counter_address: Address,
    payer: &Keypair,
    deduper: u8,
) {
    let payer_address = payer.pubkey();
    let tx = Transaction::new(
        &[payer],
        Message::new_with_blockhash(
            &[Instruction {
                program_id,
                accounts: vec![AccountMeta::new(counter_address, false)],
                data: vec![0, deduper],
            }],
            Some(&payer_address),
            &svm.latest_blockhash(),
        ),
        svm.latest_blockhash(),
    );
    svm.send_transaction(tx).unwrap();
}

fn close_program_ix(
    programdata_address: Address,
    authority: Address,
    program_id: Address,
) -> Instruction {
    Instruction::new_with_bytes(
        bpf_loader_upgradeable::id(),
        &UpgradeableLoaderInstruction::serialize(&UpgradeableLoaderInstruction::Close).unwrap(),
        vec![
            AccountMeta::new(programdata_address, false),
            AccountMeta::new(authority, false),
            AccountMeta::new_readonly(authority, true),
            AccountMeta::new(program_id, false),
        ],
    )
}

fn send(svm: &mut LiteSVM, payer: &Keypair, ixs: &[Instruction]) -> Result<(), TransactionError> {
    let tx = Transaction::new(
        &[payer],
        Message::new_with_blockhash(ixs, Some(&payer.pubkey()), &svm.latest_blockhash()),
        svm.latest_blockhash(),
    );
    svm.send_transaction(tx).map(|_| ()).map_err(|e| e.err)
}

#[test_log::test]
fn mainnet_upgrade_resizes_programdata_to_larger_elf() {
    let mut svm = LiteSVM::new();
    let payer = Keypair::new();
    let authority = payer.pubkey();
    svm.airdrop(&authority, LAMPORTS_PER_SOL).unwrap();
    let program = Address::new_unique();
    svm.add_program_from_file(
        program,
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("test_programs/target/deploy/failure.so"),
    )
    .unwrap();
    let programdata = set_program_upgrade_authority(&mut svm, program, authority);
    svm.warp_to_slot(svm.get_sysvar::<Clock>().slot + 1);

    let elf = read_counter_program();
    let expected_len = UpgradeableLoaderState::size_of_programdata(elf.len());
    assert!(svm.get_account(&programdata).unwrap().data.len() < expected_len);
    let buffer = Address::new_unique();
    let mut data = UpgradeableLoaderState::serialize(&UpgradeableLoaderState::Buffer {
        authority_address: Some(authority),
    })
    .unwrap();
    data.extend_from_slice(&elf);
    svm.set_account(
        buffer,
        Account {
            lamports: svm.minimum_balance_for_rent_exemption(data.len()),
            data,
            owner: bpf_loader_upgradeable::id(),
            ..Account::default()
        },
    )
    .unwrap();
    send(
        &mut svm,
        &payer,
        &[upgrade(&program, &buffer, &authority, &authority)],
    )
    .unwrap();
    let upgraded = svm.get_account(&programdata).unwrap();
    assert_eq!(upgraded.data.len(), expected_len);
    assert_eq!(
        &upgraded.data[UpgradeableLoaderState::size_of_programdata_metadata()..],
        elf
    );
}

#[test_log::test]
fn extend_program_minimum_applies_even_without_the_legacy_gate() {
    let mut features = LiteSVM::mainnet_feature_set();
    features.deactivate(&agave_feature_set::loader_v3_minimum_extend_program_size::ID);
    let mut svm = LiteSVM::new().with_feature_set(features);
    let payer = Keypair::new();
    let authority = payer.pubkey();
    svm.airdrop(&authority, LAMPORTS_PER_SOL).unwrap();
    let program = Address::new_unique();
    svm.add_program(program, &read_counter_program()).unwrap();
    set_program_upgrade_authority(&mut svm, program, authority);
    svm.warp_to_slot(svm.get_sysvar::<Clock>().slot + 1);
    let extend = |bytes| extend_program(&program, Some(&authority), bytes);
    assert_eq!(
        send(&mut svm, &payer, &[extend(10_239)]),
        Err(TransactionError::InstructionError(
            0,
            InstructionError::InvalidArgument
        ))
    );
    send(&mut svm, &payer, &[extend(10_240)]).unwrap();
}

#[test_log::test]
fn closed_upgradeable_program_cannot_be_invoked() {
    // The message orders the program and programdata by address, so test both orders.
    for program_first in [true, false] {
        for refund_programdata in [false, true] {
            let program_id = (1..=u8::MAX)
                .map(|i| Address::new_from_array([i; 32]))
                .find(|id| (*id < get_program_data_address(id)) == program_first)
                .unwrap();
            let authority_kp = Keypair::new();
            let authority = authority_kp.pubkey();
            let mut svm = LiteSVM::new();
            svm.airdrop(&authority, LAMPORTS_PER_SOL).unwrap();
            svm.add_program(program_id, &read_counter_program())
                .unwrap();
            let programdata_address =
                set_program_upgrade_authority(&mut svm, program_id, authority);
            let current_slot = svm.get_sysvar::<Clock>().slot;
            svm.warp_to_slot(current_slot + 1);

            let mut ixs = vec![close_program_ix(programdata_address, authority, program_id)];
            if refund_programdata {
                ixs.push(transfer(
                    &authority,
                    &programdata_address,
                    LAMPORTS_PER_SOL / 100,
                ));
            }
            send(&mut svm, &authority_kp, &ixs).unwrap();

            let invoke = Instruction::new_with_bytes(program_id, &[], vec![]);
            assert_eq!(
                send(&mut svm, &authority_kp, &[invoke]),
                Err(TransactionError::InstructionError(
                    0,
                    InstructionError::UnsupportedProgramId
                )),
                "program_first={program_first} refund_programdata={refund_programdata}"
            );
        }
    }
}

#[test_log::test]
fn programdata_not_owned_by_loader_closes_program() {
    let payer = Keypair::new();
    let program_id = Address::new_unique();
    let mut svm = LiteSVM::new();
    svm.airdrop(&payer.pubkey(), LAMPORTS_PER_SOL).unwrap();
    svm.add_program(program_id, &read_counter_program())
        .unwrap();
    let programdata_address = get_program_data_address(&program_id);
    let mut programdata = svm.get_account(&programdata_address).unwrap();
    programdata.owner = solana_sdk_ids::system_program::id();
    svm.set_account(programdata_address, programdata).unwrap();
    // Set the program again to reload it, because a programdata write does not reload it.
    let program = svm.get_account(&program_id).unwrap();
    svm.set_account(program_id, program).unwrap();

    let invoke = Instruction::new_with_bytes(program_id, &[], vec![]);
    assert_eq!(
        send(&mut svm, &payer, &[invoke]),
        Err(TransactionError::InstructionError(
            0,
            InstructionError::UnsupportedProgramId
        ))
    );
}

#[test_log::test]
fn close_upgradeable_program_keeps_vm_usable() {
    let authority_kp = Keypair::new();
    let authority = authority_kp.pubkey();
    let program_id = address!("GtdambwDgHWrDJdVPBkEHGhCwokqgAoch162teUjJse2");
    let counter_address = address!("J39wvrFY2AkoAUCke5347RMNk3ditxZfVidoZ7U6Fguf");

    let mut svm = LiteSVM::new();
    svm.airdrop(&authority, LAMPORTS_PER_SOL).unwrap();
    svm.add_program(program_id, &read_counter_program())
        .unwrap();

    let programdata_address = set_program_upgrade_authority(&mut svm, program_id, authority);
    let original_program_account = svm.get_account(&program_id).unwrap();
    let original_programdata_account = svm.get_account(&programdata_address).unwrap();

    // confirm invoking program works at start
    {
        svm.set_account(
            counter_address,
            Account {
                lamports: 5,
                data: vec![0_u8; std::mem::size_of::<u32>()],
                owner: program_id,
                ..Default::default()
            },
        )
        .unwrap();

        invoke_counter(&mut svm, program_id, counter_address, &authority_kp, 0);
        assert_eq!(
            svm.get_account(&counter_address).unwrap().data,
            1u32.to_le_bytes().to_vec()
        );
    }

    let current_slot = svm.get_sysvar::<Clock>().slot;
    svm.warp_to_slot(current_slot + 1);

    // verify we can close the program
    {
        let close_ix = close_program_ix(programdata_address, authority, program_id);
        send(&mut svm, &authority_kp, &[close_ix]).unwrap();

        assert!(svm.get_account(&programdata_address).is_none());
    }

    // verify that if we directly write to the program data address again we can still invoke the program
    {
        svm.set_account(programdata_address, original_programdata_account)
            .unwrap();
        svm.set_account(program_id, original_program_account)
            .unwrap();

        invoke_counter(&mut svm, program_id, counter_address, &authority_kp, 1);
        assert_eq!(
            svm.get_account(&counter_address).unwrap().data,
            2u32.to_le_bytes().to_vec()
        );
    }
}

#[test_log::test]
fn upgraded_program_reloads_and_runs_new_code() {
    let mut svm = LiteSVM::new();
    let payer = Keypair::new();
    let authority = payer.pubkey();
    svm.airdrop(&authority, LAMPORTS_PER_SOL).unwrap();
    let program = Address::new_unique();
    svm.add_program_from_file(
        program,
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("test_programs/target/deploy/failure.so"),
    )
    .unwrap();
    set_program_upgrade_authority(&mut svm, program, authority);

    let counter_address = Address::new_unique();
    svm.set_account(
        counter_address,
        Account {
            lamports: 5,
            data: vec![0_u8; std::mem::size_of::<u32>()],
            owner: program,
            ..Default::default()
        },
    )
    .unwrap();
    let counter_ix = Instruction {
        program_id: program,
        accounts: vec![AccountMeta::new(counter_address, false)],
        data: vec![0, 0],
    };
    assert!(send(&mut svm, &payer, &[counter_ix]).is_err());

    svm.warp_to_slot(svm.get_sysvar::<Clock>().slot + 1);
    let elf = read_counter_program();
    let buffer = Address::new_unique();
    let mut data = UpgradeableLoaderState::serialize(&UpgradeableLoaderState::Buffer {
        authority_address: Some(authority),
    })
    .unwrap();
    data.extend_from_slice(&elf);
    svm.set_account(
        buffer,
        Account {
            lamports: svm.minimum_balance_for_rent_exemption(data.len()),
            data,
            owner: bpf_loader_upgradeable::id(),
            ..Account::default()
        },
    )
    .unwrap();
    send(
        &mut svm,
        &payer,
        &[upgrade(&program, &buffer, &authority, &authority)],
    )
    .unwrap();

    invoke_counter(&mut svm, program, counter_address, &payer, 1);
    assert_eq!(
        svm.get_account(&counter_address).unwrap().data,
        1u32.to_le_bytes().to_vec()
    );
}

#[test_log::test]
fn identical_elf_upgrade_reloads_program() {
    let mut svm = LiteSVM::new();
    let payer = Keypair::new();
    let authority = payer.pubkey();
    svm.airdrop(&authority, LAMPORTS_PER_SOL).unwrap();
    let program = Address::new_unique();
    let elf = read_counter_program();
    svm.add_program(program, &elf).unwrap();
    set_program_upgrade_authority(&mut svm, program, authority);

    let counter_address = Address::new_unique();
    svm.set_account(
        counter_address,
        Account {
            lamports: 5,
            data: vec![0_u8; std::mem::size_of::<u32>()],
            owner: program,
            ..Default::default()
        },
    )
    .unwrap();

    svm.warp_to_slot(5);
    let buffer = Address::new_unique();
    let mut data = UpgradeableLoaderState::serialize(&UpgradeableLoaderState::Buffer {
        authority_address: Some(authority),
    })
    .unwrap();
    data.extend_from_slice(&elf);
    svm.set_account(
        buffer,
        Account {
            lamports: svm.minimum_balance_for_rent_exemption(data.len()),
            data,
            owner: bpf_loader_upgradeable::id(),
            ..Account::default()
        },
    )
    .unwrap();
    send(
        &mut svm,
        &payer,
        &[upgrade(&program, &buffer, &authority, &authority)],
    )
    .unwrap();

    invoke_counter(&mut svm, program, counter_address, &payer, 0);
    assert_eq!(
        svm.get_account(&counter_address).unwrap().data,
        1u32.to_le_bytes().to_vec()
    );

    // Reloading at slot 5 sets deployment_slot to 4, hiding the program at slot 4.
    svm.warp_to_slot(4);
    let invoke = Instruction {
        program_id: program,
        accounts: vec![AccountMeta::new(counter_address, false)],
        data: vec![0, 1],
    };
    assert_eq!(
        send(&mut svm, &payer, &[invoke]),
        Err(TransactionError::InstructionError(
            0,
            InstructionError::UnsupportedProgramId
        ))
    );
}

#[test_log::test]
fn transaction_reloads_program_whose_programdata_was_set_after_it() {
    let program_id = Address::new_unique();
    let mut donor = LiteSVM::new();
    donor
        .add_program(program_id, &read_counter_program())
        .unwrap();
    let programdata_address = get_program_data_address(&program_id);
    let program_account = donor.get_account(&program_id).unwrap();
    let programdata_account = donor.get_account(&programdata_address).unwrap();

    let mut svm = LiteSVM::new();
    let payer = Keypair::new();
    svm.airdrop(&payer.pubkey(), LAMPORTS_PER_SOL).unwrap();
    // Setting program before programdata caches a closed tombstone.
    svm.set_account(program_id, program_account).unwrap();
    svm.set_account(programdata_address, programdata_account)
        .unwrap();

    send(
        &mut svm,
        &payer,
        &[transfer(&payer.pubkey(), &program_id, 1)],
    )
    .unwrap();

    let counter_address = Address::new_unique();
    svm.set_account(
        counter_address,
        Account {
            lamports: 5,
            data: vec![0_u8; std::mem::size_of::<u32>()],
            owner: program_id,
            ..Default::default()
        },
    )
    .unwrap();
    invoke_counter(&mut svm, program_id, counter_address, &payer, 0);
    assert_eq!(
        svm.get_account(&counter_address).unwrap().data,
        1u32.to_le_bytes().to_vec()
    );
}
