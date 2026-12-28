use {
    crate::{
        types::{TokenBalance, TransactionBalances},
        LiteSVM,
    },
    solana_account::{AccountSharedData, ReadableAccount},
    solana_address::Address,
    solana_message::SanitizedMessage,
    spl_generic_token::{generic_token, is_known_spl_token_id},
};

pub(crate) fn collect_balances<'a>(
    message: &SanitizedMessage,
    get_account: impl Fn(&Address) -> Option<&'a AccountSharedData>,
) -> (Vec<u64>, Vec<TokenBalance>) {
    let keys = message.account_keys();
    let has_token_program = keys.iter().any(is_token_program);
    let mut native = Vec::with_capacity(keys.len());
    let mut tokens = Vec::new();
    for (index, key) in keys.iter().enumerate() {
        let account = get_account(key).filter(|account| account.lamports() != 0);
        native.push(account.map_or(0, ReadableAccount::lamports));
        if has_token_program && !message.is_invoked(index) && !is_token_program(key) {
            if let Some(balance) =
                account.and_then(|account| token_balance(index, account, &get_account))
            {
                tokens.push(balance);
            }
        }
    }
    (native, tokens)
}

fn is_token_program(key: &Address) -> bool {
    is_known_spl_token_id(&key.to_bytes().into())
}

fn token_balance<'a>(
    index: usize,
    account: &AccountSharedData,
    get_account: &impl Fn(&Address) -> Option<&'a AccountSharedData>,
) -> Option<TokenBalance> {
    let program_id = *account.owner();
    let generic_program_id = program_id.to_bytes().into();
    let token = generic_token::Account::unpack(account.data(), &generic_program_id)?;
    let mint = Address::new_from_array(token.mint.to_bytes());
    let mint_account = get_account(&mint)?;
    if mint_account.lamports() == 0 || *mint_account.owner() != program_id {
        return None;
    }
    let mint_info = generic_token::Mint::unpack(mint_account.data(), &generic_program_id)?;
    Some(TokenBalance {
        account_index: index.try_into().ok()?,
        mint,
        owner: Address::new_from_array(token.owner.to_bytes()),
        amount: token.amount,
        decimals: mint_info.decimals,
        program_id,
    })
}

impl LiteSVM {
    /// Returns the balances of a successful transaction: the live state before
    /// it, and the live state overlaid with its writable `post_accounts` after.
    pub(crate) fn collect_executed_balances(
        &self,
        message: &SanitizedMessage,
        post_accounts: &[(Address, AccountSharedData)],
    ) -> TransactionBalances {
        let (pre_balances, pre_token_balances) =
            collect_balances(message, |key| self.accounts.get_account_ref(key));
        let post_accounts: crate::HashMap<_, _> = post_accounts
            .iter()
            .map(|(key, account)| (key, account))
            .collect();
        let (post_balances, post_token_balances) = collect_balances(message, |key| {
            // A mint initialized in this transaction must be read from its post-state too.
            post_accounts
                .get(key)
                .copied()
                .or_else(|| self.accounts.get_account_ref(key))
        });
        TransactionBalances {
            pre_balances,
            post_balances,
            pre_token_balances,
            post_token_balances,
        }
    }

    /// Returns the balances of a transaction that is charged `fee` while every
    /// other write is rolled back: the post balances are the live pre balances
    /// with only the fee payer debited.
    pub(crate) fn collect_fee_only_balances(
        &self,
        message: &SanitizedMessage,
        fee: u64,
    ) -> TransactionBalances {
        let (pre_balances, pre_token_balances) =
            collect_balances(message, |key| self.accounts.get_account_ref(key));
        let mut post_balances = pre_balances.clone();
        // The fee payer is always the first account key, and fee payer
        // validation guarantees it holds at least `fee` lamports.
        post_balances[0] -= fee;
        TransactionBalances {
            post_token_balances: pre_token_balances.clone(),
            pre_balances,
            post_balances,
            pre_token_balances,
        }
    }
}
