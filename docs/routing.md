# Worker di OC Router

## Primo avvio su Linux e Windows

Scarica [l’ultima release](https://github.com/pacchio1/pacchio1-OC-control-hub/releases/latest) e scegli il solo eseguibile adatto al tuo sistema x86_64. Su Windows apri il file `.exe`. Su Linux abilita il permesso di esecuzione per l’AppImage nelle proprietà del file o con `chmod +x Routing-UI-x86_64.AppImage`. Se manca FUSE, avvia `./Routing-UI-x86_64.AppImage --appimage-extract-and-run`.

L’app include i profili, il comando di routing, SQLite e il client HTTPS per OpenRouter. Per il catalogo dei modelli, la ricarica del worker e le review serve la CLI di OpenCode. La UI cerca OpenCode nella cartella personale e nel PATH. Il menu funziona anche in assenza della CLI.

Al primo avvio viene creata la configurazione mancante di OpenCode in `~/.config/opencode` (su Windows `%USERPROFILE%\.config\opencode`). Se hai impostato `XDG_CONFIG_HOME`, la cartella è `$XDG_CONFIG_HOME/opencode`. Le nuove installazioni hanno il worker spento e il profilo `opencode` preselezionato. La UI conserva gli slot personalizzati e lo stato esistente.

Se `opencode.jsonc` o `routing` puntano ai DotFiles, premi **Crea copie locali**. L’app sostituisce i collegamenti con copie locali della configurazione e dei profili gestiti, lasciando intatti i file di origine. I collegamenti interrotti vengono segnalati.

## Impostazioni di OpenRouter

**Impostazioni** è sempre disponibile accanto a **Worker**. I due campi servono per **Analizza con il modello**.

- **Chiave API** salva `OPENROUTER_API_KEY`. Il campo è mascherato. Lasciandolo vuoto conservi la chiave salvata. Per cancellarla, premi **Rimuovi chiave** e poi **Salva impostazioni**. Se il file non contiene una chiave, viene usata l’eventuale variabile di ambiente `OPENROUTER_API_KEY`.
- **Modello per l’analisi** salva `OPENROUTER_MODEL`. Inserisci l’identificativo OpenRouter nel formato `autore/modello`. Il valore vuoto segue il modello dello slot Search del profilo attivo.

**Salva impostazioni** applica i valori alla prossima analisi. **Annulla** rilegge i dati salvati. L’app conserva le altre variabili e i commenti del file. La chiave viene scritta in chiaro. Tieni il file privato.

Il percorso è visibile nel menu. L’app usa `.env` accanto all’AppImage originale o all’EXE. Le build Cargo in `target/debug` e `target/release` usano la radice del progetto. Al primo avvio, se la cartella non è scrivibile, l’app ripiega su `~/.config/oc-router/.env` o `$XDG_CONFIG_HOME/oc-router/.env`. Un file di riserva già presente resta in uso finché non compare un file accanto al programma. Puoi indicare un percorso esplicito con `OC_ROUTER_ENV`. Su Linux i file creati o salvati dall’app hanno permessi `0600`.

## Comando facoltativo

Su Linux **Impostazioni → Collega oc-tier** crea o aggiorna il collegamento `~/.local/bin/oc-tier` al programma. Un file ordinario con lo stesso nome viene conservato. Se sposti l’AppImage, ripeti il collegamento. Puoi anche eseguire `./Routing-UI-x86_64.AppImage --oc-tier status` senza creare un collegamento.

```sh
oc-tier status
oc-tier on
oc-tier opencode
oc-tier openrouter
oc-tier free
oc-tier set free coding opencode/iceman-free
oc-tier off
```

## Profili e slot

**Worker ON** inserisce in `opencode.jsonc` il [frammento gestito](../routing/worker.inc.jsonc). Su Linux il collegamento `routing/active` sceglie il profilo. Su Windows un normale file `routing/active` memorizza il nome del profilo e i riferimenti puntano direttamente a `routing/<profilo>/<slot>`. Non servono privilegi per creare collegamenti simbolici. Al cambio di profilo, modello o stato viene eseguito `opencode reload`. Se la ricarica fallisce la modifica viene annullata.

| Slot | Uso |
| --- | --- |
| `coding` | Modello predefinito e agente Build |
| `coding-fast` | Agente per interventi piccoli |
| `coding-hard` | Agente per problemi difficili |
| `search` | Plan, Explore, General, gli agenti personalizzati elencati nel frammento e l’analisi su richiesta in assenza di OPENROUTER_MODEL |
| `review` | Revisione standard su richiesta |
| `review-final` | Revisione finale su richiesta |

In **OC Router** apri **Avanzate** sotto i quattro slot principali per modificare `coding-hard` e `review-final`. La sezione è chiusa all’avvio. Ogni profilo conserva le proprie scelte anche quando la richiudi.

Nella pagina **INFO sessioni**, **Riassunto** legge solo lo storico locale. **Analizza con il modello** aggiorna il riassunto e invia gli estratti della sessione al modello per descrivere approccio, motivazioni e verifiche. L’icona di aggiornamento nella pagina INFO sessioni ricarica subito l’elenco dal database locale.

Le descrizioni degli agenti guidano la delega. La scelta del profilo è manuale. Un esaurimento del credito o la difficoltà del prompt non cambiano automaticamente il profilo.

**Worker OFF** rimuove il modello predefinito del router, le associazioni agente-modello, gli agenti specifici di routing con i relativi prompt e i fallback OpenRouter. Gli agenti Markdown personali restano disponibili. La UI disabilita Riassunto, Analizza con il modello e Avvia review e la CLI rifiuta modifiche a tier e slot. La riattivazione recupera il profilo e i modelli salvati. Le richieste già partite possono terminare con il modello iniziale. Le scelte esplicite di sessione e le configurazioni di progetto restano indipendenti.

Per modificare i modelli usa gli slot. Se il frammento gestito viene modificato a mano o esistono chiavi globali in conflitto, il comando si ferma per conservare le personalizzazioni. Prima di aggiornare il frammento nella repo, spegni il worker con la versione precedente e ricompila l'app.

## Verifica e sviluppo

Per il normale utilizzo bastano i file della release. Il checkout conserva `build-linux.sh` per chi confeziona manualmente l’AppImage e `install-routing.sh` per chi usa la vecchia CLI Python dal checkout. L’app distribuita e il workflow GitHub non dipendono da questi script.

Con Rust e le dipendenze di Rune installate, esegui `cargo test --locked` e `cargo build --release --locked`. Su Linux `./verify.sh` verifica anche la compatibilità della CLI precedente, i clic Rune, il menu e le analisi su dati di prova. Per controllare gli agenti risolti con OpenCode 2.7 puoi usare `opencode debug agents --standalone`.

Il [workflow di release](../.github/workflows/appimage.yml) esegue test Rust e prove di primo avvio e riavvio dei pacchetti su Linux e Windows. **Actions → Release desktop x86_64 → Run workflow** crea gli artefatti di prova. Il push di un tag `v<versione>` corrispondente a `Cargo.toml` pubblica i due eseguibili e i rispettivi file `.sha256`. Dopo la pubblicazione il workflow riscarica e confronta i quattro file.

Su Linux puoi verificare il download con `sha256sum --check Routing-UI-x86_64.AppImage.sha256`. Su Windows confronta l’hash di `Get-FileHash .\Routing-UI-x86_64.exe -Algorithm SHA256` con il valore nel file `.exe.sha256`.
