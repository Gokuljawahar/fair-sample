//! A payout that can't be delivered must not hold up the other side's money.
//! On the live network this happens when an account has been deleted; here the
//! asset issuer freezes the account, which makes the transfer fail the same way.
use soroban_sdk::token::StellarAssetClient;

use super::setup::{Setup, Step, XLM};
use crate::Error;

#[test]
fn a_blocked_worker_cannot_block_the_buyers_refund_and_can_claim_later() {
    let s = Setup::new();
    let batch = s.job_at(Step::Opened);
    let admin = StellarAssetClient::new(&s.env, &s.token.address);
    admin.set_authorized(&s.worker, &false);

    s.client.reject(&batch.job_id);
    assert_eq!(s.token.balance(&s.buyer), 180 * XLM);
    assert_eq!(s.client.owed(&s.worker), 20 * XLM);
    assert!(s.client.try_claim(&s.worker).is_err(), "still blocked");
    assert_eq!(
        s.client.owed(&s.worker),
        20 * XLM,
        "a failed claim keeps the debt"
    );

    admin.set_authorized(&s.worker, &true);
    assert_eq!(s.client.claim(&s.worker), 20 * XLM);
    s.assert_paid(20 * XLM, 180 * XLM);
    assert_eq!(
        s.client.try_claim(&s.worker),
        Err(Ok(Error::NothingOwed.into()))
    );
}
