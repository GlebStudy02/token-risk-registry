# Журнал работ

Одна строка на рабочую сессию. Часы — ориентир для сравнения трудоёмкости двух реализаций (подраздел 4.7 работы), а не измерение. Строки задним числом не правятся: ошибку исправляет новая строка.

«Часть» — одно из: общее, Solidity, Anchor, стенд, эксперимент, текст.

| Дата | Часы | Часть | Что сделано | Коммит | Что не получилось и почему |
| --- | --- | --- | --- | --- | --- |
| 2026-11-16 |  | общее | Положен стартовый набор: спецификация, модель угроз, журналы. Репозиторий создан 15.11 |  |  |
| 2026-11-27 | 1.5 | Solidity | Этап 1: поставлены Foundry 1.10.1, solc 0.8.39, Slither 0.11.6, Aderyn 0.6.8 (из исходников); реализован AssessmentRegistry, 57 тестов (О1-О10, I1-I10, НФ1, покрытие 100%), ABI, сценарий Anvil и deployments/eip155-31337.json, паспорта в experiments/evm-v1/ | 0b40b61 | Официальные бинарные установщики Aderyn отозваны Cyfrin (проект закрыт), собрано из source.tar.gz релиза aderyn-v0.6.8 |
| 2026-11-27 | 1.5 | Anchor | Этап 2 (tooling-check): поставлены Solana 4.1.2, Anchor 1.2.2, Surfpool 1.8.0, Radar (3439053d8da6), mewt 4.0.0, Trident 0.12.0, Docker 29.1.3; собран каркас solana/probe; проверены LiteSVM (4/4), proptest (256 случаев, 82 с, сокращение до 2 шагов), Radar (0 чистый, 2/2 дефектных), mewt (14/16 убито, 5м45с), Surfpool (deploy + getAccountInfo + emit_cpi в getTransaction); отчёт в journal/tooling-check.md | f74e7a4 | Trident 0.12.0 падает при fuzz run с BadWorkspace на Anchor 1.2.2 (Р-16: используем proptest+LiteSVM); cargo test --release падает по OOM из-за lto=fat |
| 2026-11-27 | 0.5 | Solidity | Этап 4 (EVM): записаны 12 фикстур eth_getBlockReceipts и ожидаемых результатов в fixtures/evm/ (все операции О2-О9, приманка DecoyEmitter и отменённая транзакция), обновлён deployments/eip155-31337.json | e53ef01 | - |
| 2026-11-27 | 2.0 | Anchor | Этап 3 (solana-v1): реализована программа assessment_registry на Anchor 1.2.2 (О1-О9, 61/121 Б, emit_cpi!, Р-8..Р-13), 11 тестов LiteSVM/proptest (О1-О9, Б13, заранее пополненные PDA, I1-I10 на 256 случаях, CU publish 17.6-20.6 тыс. <= 60 тыс.), IDL в interfaces/solana/, развёртывание в offline Surfpool и deployments/solana-localnet.json, паспорта в experiments/solana-v1/ | ad3052c | Mollusk 0.17.1/0.10.3 несовместим с Anchor 1.2.2 + Agave 4.1.2 (CU сняты через LiteSVM); cargo llvm-cov дал 0% по sBPF-бинарнику (исполняется .so в VM) |
