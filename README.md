# OC Router

Gestisci i profili dei modelli, le sessioni e i consumi di OpenCode da un’unica finestra.

| Sistema | Download x86_64 | Avvio |
| --- | --- | --- |
| Windows | [Routing-UI-x86_64.exe](https://github.com/pacchio1/pacchio1-OC-control-hub/releases/latest/download/Routing-UI-x86_64.exe) | Apri il file con un doppio clic. |
| Linux | [Routing-UI-x86_64.AppImage](https://github.com/pacchio1/pacchio1-OC-control-hub/releases/latest/download/Routing-UI-x86_64.AppImage) | Abilita l’esecuzione nelle proprietà del file e aprilo. |

Basta il file del tuo sistema. I profili e SQLite sono inclusi. Per gestire il worker occorre la CLI di OpenCode, verificata con la versione 2.7. Puoi usare l’app senza scaricare il repository, compilare Rust, installare Python o eseguire script.

Se Linux non dispone di FUSE, puoi avviare lo stesso file con `./Routing-UI-x86_64.AppImage --appimage-extract-and-run`.

## Primo avvio

1. Salva il programma in una cartella personale. Aprilo per creare i profili mancanti e il file `.env`. Le impostazioni esistenti vengono conservate.
2. Attiva **Worker** in alto a destra per applicare il routing a OpenCode. In **OC Router** scegli il profilo e i modelli.
3. Per l’analisi diretta con OpenRouter, apri **Impostazioni**, inserisci la chiave API e premi **Salva impostazioni**. Il modello è facoltativo. Se lo lasci vuoto, l’analisi segue lo slot Search.

La chiave è mascherata nell’interfaccia e salvata in chiaro nel file `.env` indicato in **Impostazioni**. Non condividere quel file. **Riassunto** legge solo lo storico locale. **Analizza con il modello** invia gli estratti della sessione al modello selezionato.

[Guida al routing e alla configurazione](docs/routing.md) · [Release e checksum SHA-256](https://github.com/pacchio1/pacchio1-OC-control-hub/releases/latest)
