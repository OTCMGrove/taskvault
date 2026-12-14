# Live Stellar TESTNET deployment

Network: Stellar Testnet (`Test SDF Network ; September 2015`). All funds are Friendbot test XLM (zero value).

| Item | Value |
|---|---|
| TaskVault contract | [`CDSIOXZ2F6CO6TRUFJBRDAGIKNSLRE6EFXIOA4FSP3VAC5J6NNZZUH2I`](https://stellar.expert/explorer/testnet/contract/CDSIOXZ2F6CO6TRUFJBRDAGIKNSLRE6EFXIOA4FSP3VAC5J6NNZZUH2I) |
| Wasm hash | `73fce79ddc327caaefb70ef38d8abb910ea865ca93584804b3e2cc94646a889f` |
| Escrowed token | native XLM Stellar Asset Contract [`CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`](https://stellar.expert/explorer/testnet/contract/CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC) |
| Poster account | [`GBQI2U6NAKWQ3JWL4IFRWGJXWSRGCKCB3BZ7VANKQZDHKXIK7AIYRJGW`](https://stellar.expert/explorer/testnet/account/GBQI2U6NAKWQ3JWL4IFRWGJXWSRGCKCB3BZ7VANKQZDHKXIK7AIYRJGW) |
| Worker account | [`GCNZHJHXDG2WB7VR4BLN7FXY7ROBGH3B6KE3COLS625GGN5ARPE6QQY2`](https://stellar.expert/explorer/testnet/account/GCNZHJHXDG2WB7VR4BLN7FXY7ROBGH3B6KE3COLS625GGN5ARPE6QQY2) |
| Arbiter account | [`GADFDPMYQK6SDXXH7TXXARCNJI6R2KA5HLS5GDAVHR3YPQBLZLKCAUYY`](https://stellar.expert/explorer/testnet/account/GADFDPMYQK6SDXXH7TXXARCNJI6R2KA5HLS5GDAVHR3YPQBLZLKCAUYY) |

TaskVault needs no separate `initialize` call: it has no admin or global config; task #1 was created by the first `create_task`.

## Deployment transactions
| step | tx |
|---|---|
| upload wasm | [`6b0f402e18e6511878631677ab936c83e468ab225afd0e8813d82a40755b05a0`](https://stellar.expert/explorer/testnet/tx/6b0f402e18e6511878631677ab936c83e468ab225afd0e8813d82a40755b05a0) |
| deploy contract | [`d375452aa1cc89341c7c8f66e5b701ffe669d4a2ea5aaf5b0ca2a6cfeb27f366`](https://stellar.expert/explorer/testnet/tx/d375452aa1cc89341c7c8f66e5b701ffe669d4a2ea5aaf5b0ca2a6cfeb27f366) |

## Demo transactions (`scripts/demo.sh`, 4 tasks of 5 XLM each)
| flow | step | tx |
|---|---|---|
| A: approve | create_task(Summarise 10 Stellar docs pages into bullet points) | [`aa05434d0f86de1795f19089c5d27081525187ca5b8825294bf2b8ce7b142a7d`](https://stellar.expert/explorer/testnet/tx/aa05434d0f86de1795f19089c5d27081525187ca5b8825294bf2b8ce7b142a7d) |
| A: approve | claim | [`58d6433c191d1ca11dfa45b385bb0b707eb03a07cdc8237c59bd070cb3fc0d8e`](https://stellar.expert/explorer/testnet/tx/58d6433c191d1ca11dfa45b385bb0b707eb03a07cdc8237c59bd070cb3fc0d8e) |
| A: approve | submit | [`c37145065c9f04b9e33a07f67ef10ba643e0bcbd4c71aa5e50d103b77f886f77`](https://stellar.expert/explorer/testnet/tx/c37145065c9f04b9e33a07f67ef10ba643e0bcbd4c71aa5e50d103b77f886f77) |
| A: approve | approve | [`532c4735f636d6b4d00fab71995e1d3f7c3f796946280a34e82193d810a9250a`](https://stellar.expert/explorer/testnet/tx/532c4735f636d6b4d00fab71995e1d3f7c3f796946280a34e82193d810a9250a) |
| B: auto-release | create_task(Label 50 images) | [`fab08ebd7b7992de38e3503479a91889912935edcf41ace2c6f46481ae09e24e`](https://stellar.expert/explorer/testnet/tx/fab08ebd7b7992de38e3503479a91889912935edcf41ace2c6f46481ae09e24e) |
| B: auto-release | claim | [`3c6594b6c9cd4e91ce9679397f69b6ba9bb89f2318c3ec36d1c2f08bc2636dcb`](https://stellar.expert/explorer/testnet/tx/3c6594b6c9cd4e91ce9679397f69b6ba9bb89f2318c3ec36d1c2f08bc2636dcb) |
| B: auto-release | submit | [`db118d26bcfea54a1ac0b1266f983ad1fd280ab078b46a045edcf300ec3bb5ac`](https://stellar.expert/explorer/testnet/tx/db118d26bcfea54a1ac0b1266f983ad1fd280ab078b46a045edcf300ec3bb5ac) |
| B: auto-release | auto_release (called by a third party) | [`33784b29eeaa4bdff1b36d5cd5512b891a926829dd55893b5238aba131269a4f`](https://stellar.expert/explorer/testnet/tx/33784b29eeaa4bdff1b36d5cd5512b891a926829dd55893b5238aba131269a4f) |
| C: dispute 70/30 | create_task(Write unit tests for a parser) | [`886b0da6106a7f49c967e5d4e7661638fe9bb6f31eae7894b8623fca6c74cec9`](https://stellar.expert/explorer/testnet/tx/886b0da6106a7f49c967e5d4e7661638fe9bb6f31eae7894b8623fca6c74cec9) |
| C: dispute 70/30 | claim | [`59c185bb9914c8d2af9e8439a5ca3c49a8941193c2ffc01c046e344f73fd9589`](https://stellar.expert/explorer/testnet/tx/59c185bb9914c8d2af9e8439a5ca3c49a8941193c2ffc01c046e344f73fd9589) |
| C: dispute 70/30 | submit | [`a67928cf73e273d6d0000ac2e3b03a412bb76821853f75423fb873e88f298767`](https://stellar.expert/explorer/testnet/tx/a67928cf73e273d6d0000ac2e3b03a412bb76821853f75423fb873e88f298767) |
| C: dispute 70/30 | reject | [`4f56a26fc8494e268c4477a8260bc17d1d3626566a37be5dae64d7f10b52c787`](https://stellar.expert/explorer/testnet/tx/4f56a26fc8494e268c4477a8260bc17d1d3626566a37be5dae64d7f10b52c787) |
| C: dispute 70/30 | resolve 70% | [`dd87c3cba4a3152e27d18a0d2b2e0efe9e530934246e1e5e1eb02651cddee8b6`](https://stellar.expert/explorer/testnet/tx/dd87c3cba4a3152e27d18a0d2b2e0efe9e530934246e1e5e1eb02651cddee8b6) |
| D: cancel | create_task(Translate README to Spanish) | [`bc24ad3067893da8115aeb9046aa743bcc8ee1d7e30603fd059a43f0b069b6ca`](https://stellar.expert/explorer/testnet/tx/bc24ad3067893da8115aeb9046aa743bcc8ee1d7e30603fd059a43f0b069b6ca) |
| D: cancel | cancel | [`45aacb28894678434d382f1993dfca0d6b6ff9ec262c21e0558fbaaf1d03e090`](https://stellar.expert/explorer/testnet/tx/45aacb28894678434d382f1993dfca0d6b6ff9ec262c21e0558fbaaf1d03e090) |

Final on-chain state after the demo: task 1 `Paid`; task 2 `Paid` (auto-released by a third party); task 3 `Resolved` (70% worker / 30% poster); task 4 `Cancelled`. Worker reputation `completed=2, disputes_won=1`; poster `rejections=1`; vault balance 0 XLM.

Re-verify everything: `./scripts/verify.sh` (queries Horizon testnet for every hash above).
