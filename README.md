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

## L'appli (dossier `docs/`)

Une page web qui lit les prix en direct et fait le calcul avec le même code Rust, compilé en WebAssembly.
Pour reconstruire le moteur après une modification de `src/lib.rs` :

```
rustup target add wasm32-unknown-unknown
cargo build --release --lib --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/outil_silvers.wasm docs/calcul.wasm
```

`docs/prix.json` et `docs/historique.json` sont une photo des prix et des ventes, utilisée seulement si les prix en direct ne répondent pas.
