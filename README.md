# Campo Minado

Campo minado em Rust com interface de terminal e sistema de itens.

## Como jogar

Revele todas as células seguras sem pisar em minas. A cada célula revelada você tem chance de ganhar um item que pode salvar sua vida na próxima jogada.

## Controles

| Tecla | Ação |
|-------|------|
| Setas | Mover cursor |
| `Space` / `Enter` | Revelar célula |
| `F` | Colocar / remover flag |
| `1` | Usar Escudo |
| `2` | Usar Sonda |
| `3` | Usar Radar |
| `4` | Usar Kit Defuse |
| `R` | Reiniciar partida |
| `Q` / `Esc` | Sair |

## Itens

| Item | Efeito |
|------|--------|
| **Escudo** | Absorve a próxima explosão — você sobrevive e a mina é removida |
| **Sonda** | Revela automaticamente uma célula segura próxima a área já aberta |
| **Radar** | Marca com `!` todas as minas em área 5×5 ao redor do cursor (dura 3 jogadas) |
| **Kit Defuse** | Remove permanentemente uma mina da célula onde o cursor está |

Itens dropam com ~28% de chance a cada célula revelada.

## Regras

- Grid **20×14** com **35 minas**
- A primeira jogada nunca explode (área 3×3 ao redor é protegida)
- Vitória ao revelar todas as células seguras
- Score: +10 por célula, +40 defuse, +60 escudo absorvido, +300 vitória

## Como rodar

Requer [Rust](https://rustup.rs/) instalado.

```bash
git clone https://github.com/Taino-Edu/rust_game_one.git
cd rust_game_one
cargo run
```

## Dependências

- [`crossterm`](https://crates.io/crates/crossterm) — interface de terminal multiplataforma
- [`rand`](https://crates.io/crates/rand) — geração de números aleatórios
