# Testnet results

Written by `npm run demo` on 2026-12-24T07:15:14.816Z. Testnet is reset a few times a
year; after a reset these links stop working, and `npm run deploy` then `npm run demo`
makes new ones.

Contract: [`CBYPO5O4W4E7CW5EMVFUOQ735PJUS4PPEKQP455XZRF6S5MLNL43LXDX`](https://stellar.expert/explorer/testnet/contract/CBYPO5O4W4E7CW5EMVFUOQ735PJUS4PPEKQP455XZRF6S5MLNL43LXDX)

| Path | Outcome | Worker is paid | Buyer gets back | Rows the buyer can read |
| --- | --- | --- | --- | --- |
| Good work, accepted | Paid | 200 XLM | 0 XLM | 200 of 200 |
| Rejected after the sample | Rejected | 20 XLM | 180 XLM | 20 of 200 |
| Wrong keys for three rows, proven by the buyer | CheatProven | 0 XLM | 200 XLM | 197 of 200 |

## Good work, accepted (job 1)

| Step | Transaction |
| --- | --- |
| Buyer locks 200 XLM (job 1) | [`14855a6bba3a42b444697428dbf32ca5a7c1813b8e249eb5b0cca607a6b2e061`](https://stellar.expert/explorer/testnet/tx/14855a6bba3a42b444697428dbf32ca5a7c1813b8e249eb5b0cca607a6b2e061) |
| Worker commits the encrypted work | [`043853977d69568f3f27be58eb45b809ac9dd679fe2e821afc87380f37af4ff8`](https://stellar.expert/explorer/testnet/tx/043853977d69568f3f27be58eb45b809ac9dd679fe2e821afc87380f37af4ff8) |
| Buyer confirms the file and reveals their secret | [`62fd7a2b203058fe0fd0bfdfade0b3bf9c5f1e889d03564ef2a203685526ba44`](https://stellar.expert/explorer/testnet/tx/62fd7a2b203058fe0fd0bfdfade0b3bf9c5f1e889d03564ef2a203685526ba44) |
| Worker reveals their secret and opens 20 rows | [`fa61a033a5f874e86ffb79eace66b13959a07ab6d9b3f013162fe155b73a055d`](https://stellar.expert/explorer/testnet/tx/fa61a033a5f874e86ffb79eace66b13959a07ab6d9b3f013162fe155b73a055d) |
| Buyer accepts | [`bbe8b96b2ecd4dbd8ff51804a1fca4adc289ae42ac93fb4d4af1f240059cb85f`](https://stellar.expert/explorer/testnet/tx/bbe8b96b2ecd4dbd8ff51804a1fca4adc289ae42ac93fb4d4af1f240059cb85f) |
| Worker releases the master key | [`c4889bf4d7a6d458336b4c9bf4dbaa3c68a2f7060f6512bf88878f44e485f18f`](https://stellar.expert/explorer/testnet/tx/c4889bf4d7a6d458336b4c9bf4dbaa3c68a2f7060f6512bf88878f44e485f18f) |
| Challenge window ends, worker collects | [`3e1d6821c08d20b2f86bfee34e8d565a06f0bf8ac884a7799534e5f058fcd25e`](https://stellar.expert/explorer/testnet/tx/3e1d6821c08d20b2f86bfee34e8d565a06f0bf8ac884a7799534e5f058fcd25e) |

## Rejected after the sample (job 2)

| Step | Transaction |
| --- | --- |
| Buyer locks 200 XLM (job 2) | [`6753d9de2db4337b7a3cb7a473a80808045dc34726fcdd310eac40291c3ee41b`](https://stellar.expert/explorer/testnet/tx/6753d9de2db4337b7a3cb7a473a80808045dc34726fcdd310eac40291c3ee41b) |
| Worker commits the encrypted work | [`8916226903c1e63882ce4995ec1200e035990e1d6b674a5c8e50c6a27b04e3e8`](https://stellar.expert/explorer/testnet/tx/8916226903c1e63882ce4995ec1200e035990e1d6b674a5c8e50c6a27b04e3e8) |
| Buyer confirms the file and reveals their secret | [`3300dfbf010ccadd2d6f211489ae4b2278a74b393dca0c16bcbfebc93ab469c0`](https://stellar.expert/explorer/testnet/tx/3300dfbf010ccadd2d6f211489ae4b2278a74b393dca0c16bcbfebc93ab469c0) |
| Worker reveals their secret and opens 20 rows | [`28578bdf6b6b1adf378a94f4f103d70a5c6441cb616dac0e679151387c351c5d`](https://stellar.expert/explorer/testnet/tx/28578bdf6b6b1adf378a94f4f103d70a5c6441cb616dac0e679151387c351c5d) |
| Buyer rejects | [`91d033a7a8699cfee4995364fb2c52cd27c16977bd448f22749bec4f2ba14af3`](https://stellar.expert/explorer/testnet/tx/91d033a7a8699cfee4995364fb2c52cd27c16977bd448f22749bec4f2ba14af3) |

## Wrong keys for three rows, proven by the buyer (job 3)

| Step | Transaction |
| --- | --- |
| Buyer locks 200 XLM (job 3) | [`796842c308a6f71762982cf73f6003bc21078a08879c862e32ca988aaaaf3371`](https://stellar.expert/explorer/testnet/tx/796842c308a6f71762982cf73f6003bc21078a08879c862e32ca988aaaaf3371) |
| Worker commits the encrypted work | [`11392574b36328c6761e60b3b71159aefc5513a968e3380d18553e863cdb0f18`](https://stellar.expert/explorer/testnet/tx/11392574b36328c6761e60b3b71159aefc5513a968e3380d18553e863cdb0f18) |
| Buyer confirms the file and reveals their secret | [`37df28767deb01b6a586240c3842793b259258d4530c2cc9d0632fbe5bdcf158`](https://stellar.expert/explorer/testnet/tx/37df28767deb01b6a586240c3842793b259258d4530c2cc9d0632fbe5bdcf158) |
| Worker reveals their secret and opens 20 rows | [`1ba8753d219348beaa304aaf2224c0f8cef9fc12e70671a32fbb2964f8abc17e`](https://stellar.expert/explorer/testnet/tx/1ba8753d219348beaa304aaf2224c0f8cef9fc12e70671a32fbb2964f8abc17e) |
| Buyer accepts | [`4c464fefebc4ad8189708195fa88e1489102a6d2f6c32f2e2a4736ff4a9ea300`](https://stellar.expert/explorer/testnet/tx/4c464fefebc4ad8189708195fa88e1489102a6d2f6c32f2e2a4736ff4a9ea300) |
| Worker releases the master key | [`2bde1e0da4fa108e689b97fa9f7cc3bd8c4910373fd61f01aa380af4519ca9f0`](https://stellar.expert/explorer/testnet/tx/2bde1e0da4fa108e689b97fa9f7cc3bd8c4910373fd61f01aa380af4519ca9f0) |
| Buyer proves the key for hidden row 31 is wrong | [`55f2c2e53ca40d2ef672bb4937816882e277d30643df2f37a5392261d86784f2`](https://stellar.expert/explorer/testnet/tx/55f2c2e53ca40d2ef672bb4937816882e277d30643df2f37a5392261d86784f2) |
