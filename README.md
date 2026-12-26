# Solana Level 1: токен-программа на Anchor

Решение итоговых заданий курса Superteam KZ «Solana для разработчиков». Основа: [starter-проект](https://github.com/SuperteamKZ/education).

| Задание | Ветка | Что добавлено |
| --- | --- | --- |
| 1 | `task/01-tests` | тесты всех инструкций токен-программы |
| 2 | `task/02-burn` | инструкция `burn_tokens` |
| 3 | `task/03-escrow` | программа `programs/escrow` |

Каждая следующая ветка продолжает предыдущую.

## Версии

| Инструмент | Версия |
| --- | --- |
| Anchor CLI и crates | 1.1.2 |
| Solana CLI | 3.1.10 |
| Rust | 1.89.0 (`rust-toolchain.toml`) |
| LiteSVM | 0.10.0 |

Токены в тестах создаются через Token-2022. Код программы использует `anchor_spl::token_interface`, переводы идут только через `transfer_checked`.

## Запуск

```bash
anchor build --ignore-keys
cargo test --workspace --locked
```

`--ignore-keys` нужен, потому что keypair программы намеренно не хранится в Git. Тесты загружают `.so` из `target/deploy`, поэтому сборка идёт первой.

Ожидаемый результат: сборка без ошибок, все тесты со статусом `ok`, `0 failed`. Те же команды выполняет GitHub Actions (`.github/workflows/ci.yml`).

## Токен-программа

| Инструкция | Что делает |
| --- | --- |
| `create_token` | создаёт mint с заданными decimals и authority |
| `create_token_account` | создаёт associated token account владельца |
| `mint_tokens` | выпускает токены, подписывает mint authority |
| `transfer_tokens` | переводит токены через `transfer_checked` |
| `burn_tokens` | сжигает токены владельца через `burn_checked` |

### Проверки `burn_tokens`

Все проверки выполняет программа, непроверенных аккаунтов (`UncheckedAccount`) в инструкции нет.

| Аккаунт | Ограничение | Ошибка |
| --- | --- | --- |
| `authority` | `Signer` | 3010 `AccountNotSigner` |
| `mint` | `mut`, `mint::token_program = token_program` | 2022 `ConstraintMintTokenProgram` |
| `token_account` | `mut`, `token::mint = mint` | 2014 `ConstraintTokenMint` |
| `token_account` | `token::authority = authority` | 2015 `ConstraintTokenOwner` |
| `token_account` | `token::token_program = token_program` | 2021 `ConstraintTokenTokenProgram` |
| `token_program` | `Interface<TokenInterface>`: только Token Program или Token-2022 | 3008 `InvalidProgramId` |

В обработчике проверяются `amount > 0` (6000 `AmountMustBePositive`) и достаточный баланс (6002 `InsufficientBalance`). Decimals для `burn_checked` берутся из mint, а не от клиента.

Сжигать может только владелец token account. Delegate намеренно не поддерживается.

## Тесты

Каждый негативный тест проверяет точный код ошибки и то, что mint и token accounts не изменились ни на байт.

| Файл | Успешный сценарий | Отказы |
| --- | --- | --- |
| `create_token.rs` | decimals, mint и freeze authority, supply, программа-владелец | повторное создание того же mint |
| `create_token_account.rs` | owner, mint, token program, нулевой баланс | token program не от этого mint |
| `mint_tokens.rs` | рост баланса получателя и supply | нулевая сумма, чужой authority, другой mint |
| `transfer_tokens.rs` | оба баланса изменились, supply прежний | нулевая сумма, чужой authority, другой mint (в `mint` и в `destination`), одинаковые source и destination |
| `burn_tokens.rs` | баланс и supply уменьшились на одну сумму, сжигание всего баланса | нулевая сумма, чужой authority, нет подписи, другой mint, недостаточный баланс, чужая token program |

Общий код тестов лежит в `tests/common/mod.rs`.

Одинаковые source и destination Anchor 1.x отклоняет сам (`ConstraintDuplicateMutableAccount`, 2040), ещё до собственной проверки программы `SourceEqualsDestination`. Тест фиксирует именно это поведение.

## Безопасность

В репозитории нет keypair, seed phrase и `.env`: `target/`, `.keys/` и `*.json` исключены через `.gitignore`. Правила описаны в [SECURITY.md](SECURITY.md).
