use {
    litesvm::{error::LiteSVMError, LiteSVM},
    solana_address::Address,
    solana_loader_v3_interface::get_program_data_address,
    solana_sdk_ids::{bpf_loader, bpf_loader_upgradeable},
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
