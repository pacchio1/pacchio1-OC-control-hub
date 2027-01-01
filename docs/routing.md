# Worker di OC Router

Il pulsante in alto a destra e `oc-tier` modificano la configurazione globale di OpenCode. La UI incorpora lo stesso script Python e lo stesso frammento JSONC della CLI. Per i cambi di profilo, modello o stato viene eseguito `opencode reload`. Se la ricarica fallisce, il programma ripristina il file precedente e segnala l'errore.

## Installazione su Linux

Con OpenCode e Python 3 (`/usr/bin/python3`) installati, rendi eseguibile l'AppImage e avviala. Al primo avvio la UI crea i profili e gli slot mancanti con i valori incorporati. Su una nuova installazione il worker parte spento con il profilo `opencode` preselezionato. Attivalo con il pulsante in alto a destra.

La configurazione si trova in `${XDG_CONFIG_HOME:-$HOME/.config}/opencode`. Per installare anche il comando `oc-tier` o migrare una configurazione collegata ai DotFiles, esegui `./install-routing.sh` dalla radice della repo. L'installer crea copie locali dei collegamenti `opencode.jsonc` e `routing` e conserva lo stato, il tier e gli slot esistenti. Collega `~/.local/bin/oc-tier` alla repo. Se sposti il checkout, ripeti l'installazione.

## Uso

```sh
oc-tier status
oc-tier on
oc-tier opencode
oc-tier openrouter
oc-tier free
oc-tier set free coding opencode/iceman-free
oc-tier off
```

**Worker ON** aggiunge a `opencode.jsonc` il contenuto di [worker.inc.jsonc](../routing/worker.inc.jsonc). OpenCode risolve i riferimenti `{file:routing/active/<slot>}` alla ricarica. Il link `routing/active` sceglie uno dei tre profili. Puoi cambiarlo dall'app, dal tray tramite `oc-tier` o dalla CLI.

| Slot | Uso |
| --- | --- |
| `coding` | Modello predefinito e agente Build |
| `coding-fast` | Agente per interventi piccoli |
| `coding-hard` | Agente per problemi difficili |
| `search` | Plan, Explore, General, gli agenti personalizzati elencati nel frammento e l’analisi su richiesta in assenza di OPENROUTER_MODEL |
| `review` | Revisione standard su richiesta |
| `review-final` | Revisione finale su richiesta |

In **OC Router** apri **Avanzate** sotto i quattro slot principali per modificare `coding-hard` e `review-final`. La sezione è chiusa all’avvio. Ogni profilo conserva le proprie scelte anche quando la richiudi.

Nella pagina **INFO sessioni**, **Riassunto** legge solo lo storico locale. **Analizza con il modello** aggiorna il riassunto e invia gli estratti della sessione al modello per descrivere approccio, motivazioni e verifiche. Per usare direttamente OpenRouter, configura `OPENROUTER_API_KEY` e `OPENROUTER_MODEL` nel file `.env` accanto all’AppImage (nelle build locali va bene anche quello nella cartella del progetto). Lascia vuoto il modello per seguire lo slot Search. L’icona di aggiornamento nella pagina INFO sessioni ricarica subito l’elenco dal database locale.

Le descrizioni degli agenti guidano la delega. La scelta del profilo è manuale. Un esaurimento del credito o la difficoltà del prompt non cambiano automaticamente il profilo.

**Worker OFF** rimuove il modello predefinito del router, le associazioni agente-modello, gli agenti specifici di routing con i relativi prompt e i fallback OpenRouter. Gli agenti Markdown personali restano disponibili. La UI disabilita Riassunto, Analizza con il modello e Avvia review e la CLI rifiuta modifiche a tier e slot. La riattivazione recupera il profilo e i modelli salvati. Le richieste già partite possono terminare con il modello iniziale. Le scelte esplicite di sessione e le configurazioni di progetto restano indipendenti.

Per modificare i modelli usa gli slot. Se il frammento gestito viene modificato a mano o esistono chiavi globali in conflitto, il comando si ferma per conservare le personalizzazioni. Prima di aggiornare il frammento nella repo, spegni il worker con la versione precedente e ricompila l'app.

## Verifica

`./verify.sh` copre le transizioni dei tre profili, il ripristino in caso di errore, la migrazione e i clic Rune in una home temporanea. Per controllare gli agenti risolti con OpenCode 2.7 usa `opencode debug agents --standalone`.

## Release desktop x86_64

Il [workflow di release](../.github/workflows/appimage.yml) crea una release GitHub quando invii un nuovo tag che inizia con `v` seguito da una cifra. Per pubblicare la versione 0.1.0 dal commit corrente esegui:

```sh
git tag v0.1.0
git push origin v0.1.0
```

La release contiene `Routing-UI-x86_64.AppImage` per Linux e `Routing-UI-x86_64.exe` per Windows, con i rispettivi file `.sha256`. Per provare le build senza pubblicare, apri **Actions → Release desktop x86_64 → Run workflow** e scarica gli artefatti.

Dopo il download, verifica il checksum e rendi eseguibile l’AppImage.

```sh
sha256sum --check Routing-UI-x86_64.AppImage.sha256
chmod +x Routing-UI-x86_64.AppImage
```
