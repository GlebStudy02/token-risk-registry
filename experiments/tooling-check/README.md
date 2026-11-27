# Паспорт прогонов этапа 2 (tooling-check)

- Дата: 2026-11-27
- Коммит каркаса `solana/`: `f74e7a42e4c0bcf8022188583707ed680b0cb71a`
- Зерно `proptest`: `0x5370656374726532` (ChaCha, 256 случаев, до 20 шагов, 3 ключа)
- Инструменты:
  - `rustc 1.99.1 (58cf8f9c3 2026-10-13)`
  - `solana-cli 4.1.2 (src:182084b8; feat:c763ae0a, client:Agave)`
  - `anchor-cli 1.2.2` (`otter-sec/anchor`)
  - `litesvm 0.15.0`, `proptest 1.12.0`
  - `radar` (коммит `3439053d8da6339606ec6aee604cf2e1855e43e0`, образ от 2026-09-07, 45 шаблонов)
  - `trident-cli 0.12.0`
  - `mewt 4.0.0`
  - `surfpool 1.8.0`
  - `Docker 29.1.3`, `Docker Compose 2.40.3`

## Каталоги сырых выводов

- `litesvm/`: `anchor-build.txt`, `test-probe.txt`
- `proptest/`: `proptest-pass.txt`, `proptest-shrink.txt`
- `radar/`: `clean.txt`, `clean.json`, `variant-a-missing-signer.patch`, `variant-a.txt`, `variant-a.json`, `variant-b-unchecked-counter.patch`, `variant-b.txt`, `variant-b.json`
- `trident/`: `install.txt`, `fuzz-attempt.txt`
- `mewt/`: `mutate.txt`, `run.txt`, `status.txt`, `results.txt`
- `surfpool/`: `surfpool-startup.txt`, `genesisHash.json`, `anchor-deploy.txt`, `test-surfpool.txt`, `getAccountInfo.json`, `getTransaction.json`
