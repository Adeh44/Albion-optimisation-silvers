# Outil silvers Albion 💰

Calcule ce que rapporte chaque chaîne peau → cuir → veste de mercenaire sur le serveur Europe,
avec les vrais prix du marché (Albion Online Data Project), les taxes sans premium et l'atelier.

```
cargo run --release                     # réglages de base
cargo run --release -- --focus          # avec focus
cargo run --release -- --bonus-jour 20  # jour de bonus de production
```

Autres options : `--premium`, `--veste-sans-bonus`, `--atelier 800`.

Le calcul est dans `src/lib.rs` (sans internet, pour pouvoir le réutiliser dans une appli web).
