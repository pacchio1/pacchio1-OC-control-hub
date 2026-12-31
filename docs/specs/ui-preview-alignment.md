# Allineamento dell’app Rune a ui-preview.html

La spec precedente (HTML verso Rune) è obsoleta. Il riferimento è ora il mock
invariato. Si interviene solo su src/main.rs, questa spec e verify.sh.

## Riferimento visivo

Questa versione segue le pagine visibili in `ui-preview.html`. Il Router mostra
coding, coding-fast, review e search. Come nel mock, review-final resta nei
dati per ciascun tier. Skill, Plugin e Agents mostrano gli elenchi di esempio.
Le note di Sessioni e Router restano visibili.

## Finestra e navigazione

- Dimensioni iniziali e minime 940 × 460. Bordo interno di 1 px #333,
  padding utile 20 px, distanza fra header e contenuto 14 px.
  Il corpo scorre se supera lo spazio disponibile. Header fisso.
- Sfondo #1c1c1e, testo #f2f2f2, secondario #b8b8b8, accento #3b82f6,
  pannelli #252528, bordi #3a3a3d. Sans integrato Inter, interlinea 1,2.
- Apertura su INFO sessioni. Seguono OC Router, Skill, Plugin e Agents.
  Pulsanti 36 × 36, raggio 8, gap 6,
  SVG da ICONS centrati a 20 × 20 con currentColor sostituito prima della
  rasterizzazione. Pulsante attivo #2a2f3a con bordo #4b6ea8 e icona chiara,
  altri trasparenti con icona secondaria. Titolo 20/600 dopo 14 px.
- Switch globale a destra 42 × 24. Pallino bianco 18 px a y=3 e x=3 o 21.
  Etichetta 13 px. Routing attivo in blu all’avvio, disattivato in #555.

## Sessioni

Le quattro righe di SESSIONS usano intestazioni 12/600 secondarie, celle
13 px con padding 8 × 10 e separatore inferiore di 1 px. Path e attività
occupano 320 e 170 px più padding. La colonna progetto assorbe lo spazio
aggiuntivo. Selezione iniziale della prima riga, sfondo #2a2f3a.
Stato 11 px con coppie #1f4d2a/#9be3a6 e #3a3a3d/#cfcfcf.
Attività 13/600 secondo DETAIL_COLORS, anche nel dettaglio.
Il clic aggiorna progetto, path, modello e attività. Titolo del pannello
13/600, modello e descrizione 16 px. Nota del mock 12 px #888.

## Router

Tier 13/600 e radio distanziati di 16 px. Griglia a due colonne uguali
con gap 12 px. Schede con raggio 8 e padding orizzontale 12, verticale 10.
Nome 13/600, Modello 12 secondario, selettore 13 px alto 32 con raggio 6,
sfondo #1a1a1c e bordo #555. Il menu ancorato elenca POSSIBLE per il tier.
Scelte iniziali da DATA, conservate in memoria per tier e slot. Disattivando
il routing il corpo passa a opacità 0,45 e blocca radio e selettori.
Resta la nota originale 12 px #888, senza messaggi aggiuntivi.

## Skill, Plugin e Agents

La sezione mostra il titolo, i percorsi ON e OFF e una griglia di schede con
larghezza minima 260 px e gap 10 px. A 940 px ci sono tre colonne. I nomi
sono a sinistra e gli interruttori 42 × 24 a destra. All'avvio sono attivi
sei elementi in Skills, due in Plugin e sette in Agents.

Il clic sposta la voce in fondo al gruppo di destinazione. Le voci spente
seguono quelle attive e hanno opacità 0,55. La riga Azione mostra il comando
simulato. Nessun comando viene eseguito e nessun file viene spostato. Gli
elenchi e l'ultima azione di ogni pagina restano in memoria durante la
navigazione e funzionano anche con il routing disattivato.

## Verifica

Eseguire `./verify.sh` dalla copia locale con cache Cargo e librerie di sistema
già presenti. Controlla SHA-256 del mock, dei test Rust e dei controlli Python,
esegue test e build release e debug con lockfile e modalità offline. Il binario
debug espone gli strumenti headless di Rune. La verifica genera PNG e alberi
JSON temporanei, riproduce clic e confronta dati e geometria. Per ognuno dei
tre elenchi verifica anche lo spegnimento, il cambio di pagina e la
riattivazione con routing spento. Usa Bash,
sha256sum, sed e Python 3 standard, senza installazioni. Ogni modifica ai test
congelati richiede revisione esplicita, senza ridurre la copertura.

Le scene Rune sono `sessions`, `working`, `router`, `off`, `skills`, `plugins`
e `agents`. Per acquisire una pagina usare ad esempio
`cargo run --locked --offline -- --scene skills --scale 1 --snap target/skills.png`.

Per l'AppImage Linux x86_64 si può preparare una copia temporanea di
`AppDir`, sostituire `usr/bin/routing-ui` nella copia con la build release e
generare `routing-ui.png` a 256 × 256 dal file SVG con `rsvg-convert`.
`appimagetool` crea il collegamento `.DirIcon` e il pacchetto. Per verificare
la release, avviare l'AppImage e acquisire la sua finestra nativa.
