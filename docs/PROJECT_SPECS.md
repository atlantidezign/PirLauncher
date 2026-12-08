# PirLauncher
PirlAGA's Game Launcher


## 01. Generatore di dati
innanzitutto siamo in E:\ 

fammi uno scriptino node.js che legge il contenuto delle cartelle di e:\, per ognuna legge i nomi delle sottocartelle di primo livello
e genera un json gerarichico con
cartella sulla root -> N sottocartelle di primo livello

fai tutto in una cartella "e:\PirLauncher\" (ovviamente escludendola dalla lista) il file node chiamalo "generate_data.js".
fai che il json viene creato dentro la cartella "E:\PirLauncher\data" e il json lo chiami "games_list.json"
creati una lista delle cartelle da escludere, oltre a "PirLauncher" anche "RECYCLE.BIN" e "System Volume Information".

inoltre per ogni elemento delle sottocartelle devi prevedere icon (path a png o simile) e exe (path), sempre mantenendo la gerarchia 
(ovvero le cartelle root - collassabili - e le sottocartelle che sono i giochi)!
facciamo cosi per ogni sottocartella se c'e' un .exe immediatamente figlio mette quello come path dell'exe (deve ignorare ulteriori sottocartelle, come "Redist" etc).
e come icona se puo' la estrae da quell'exe creando un file png in una sottocartella /data/icons/ (controllando prima che già non esista, in quel caso non la ri-estrae).

una cosa importante è che gli elementi deve metterli tutti, anche se non trova l'exe (e quindi l'icona), lascia i campi vuoti o mette dei placeholder.
per l'exe, se trova piu exe all'interno, devono avere almeno parti del nome della cartella nel loro nome, e sceglie quello piu probabile.
dobbiamo quindi creare un modo per prevedere degli override specifici basati sul nome cartella che gli offrano il path relativo dell'exe, cosi lui sa dove prenderlo anche per l'icona.
es. non puo' succedere che "E:\__GAMES_1\007 First Light" non compare nella lista, presumo perchè l'exe (qui in "Retail\007FirstLight.exe") è in una ulteriore sottocartella non al suo interno...
facciamo che un elenco json di questi override lo carica da data/pirlauncher_overrides.json se presente, altrimenti lo crea, mettendo tutti quelli che ne necessitano (ovvero quelli di cui non ha trovato l'exe).


## 02. Launcher app
la mia idea è di creare un launcher con icone e click per far partire il gioco, fatto in tecnologia "tauri" e piu' snello possibile.
quindi il passo successivo, avendo la lista con i dati "E:\PirLauncher\data\games_list.json",
di cui un esempio qui
```
 "categories": [
    {
      "name": "__EMU",
      "games": [
        {
          "name": "MAMEUI",
          "exe": "E:\\__EMU\\MAMEUI\\mameui.exe",
          "icon": "data/icons/MAMEUI.png"
        },
        {
          "name": "PCSX2",
          "exe": "E:\\__EMU\\PCSX2\\pcsx2-qtx64-avx2.exe",
          "icon": "data/icons/PCSX2.png"
        }
      ]
    },
    {
      "name": "__GAMES_1",
      "games": [
        {
          "name": "Bloons.TD.6.v40.0.7456",
          "exe": "E:\\__GAMES_1\\Bloons.TD.6.v40.0.7456\\BloonsTD6.exe",
          "icon": "data/icons/Bloons.TD.6.v40.0.7456.png"
        },
        {
          "name": "Deep.Rock.Galactic.Survivor.Build.13465857",
          "exe": "E:\\__GAMES_1\\Deep.Rock.Galactic.Survivor.Build.13465857\\DRG Survivor.exe",
          "icon": "data/icons/Deep.Rock.Galactic.Survivor.Build.13465857.png"
        },
        {
          "name": "Defend The Bits",
          "exe": "E:\\__GAMES_1\\Defend The Bits\\DefendTheBits.exe",
          "icon": "data/icons/Defend The Bits.png"
        }
	  ]
	}
]
```
è creare l'applicativo tauri.
fai una sottocartella dentro "e:\PirLauncher\app_sources\" per questo progetto

l'applicazione tauri è molto semplice legge la lista games_list.json e la mostra, sempre in modalità gerarchica e con il primo livello collassabile; ogni gioco ha icona e nome, e cliccando si lancia l'exe.
è presente anche una barra filtro per nome. e due bottoni collassa tutto/apri tutto che collassano/decollassano le cartelle della root.

dobbiamo anche mettere l'icona all'applicativo tauri, ti allego la icon.png e la icon.ico vedi tu quale preferisci.
esteticamente fallo moderno ed accattivante, dinamico. stile dark e colore principale dall'icona: #0963b6.


nota bene: il nome è "PirLauncher" senza spazi.


non serve che mi riporti nella chat i sorgenti dei files che crei o modifichi, scrivi direttamente i file aggiornati


la finestra è headless e nell'applicazione sono replicati titolo, bottoni e comportamenti, al click dei bottoni o al drag sulla barra, di sistema.


## Stile estetico
Secondo il seguente skill "Liquid Glass UI". 
Il Font usato è "Poppins".

---
name: liquid-glass-ui
description: Progetta e sviluppa interfacce utente in stile Apple Liquid Glass (iOS 26 / visionOS) con rifrazione ottica, riflessi speculari dinamici e fisica fluida.
---

### Liquid Glass UI Design Skill

Quando generi interfacce, mockup o codice frontend, applica rigorosamente i principi del **Liquid Glass** (non il vecchio Glassmorphism opaco).

#### 1. Materiale e Ottica (Vero Vetro, non Rettangoli Grigi)
- **Trasparenza limpida + Rifrazione:** Evita pannelli lattiginosi piatti (`rgba(255,255,255,0.6)`). Usa sfondi ad alta trasparenza combinati con `backdrop-filter: blur(16px) saturate(180%)` e, su web, filtri SVG (`feTurbulence` + `feDisplacementMap`) sui bordi per simulare la curvatura ottica della luce.
- **Bordi speculari (Rim Light):** Applica bordi sottili (`1px`) con gradienti direzionali (es. luce intensa in alto a sinistra, riflesso morbido in basso a destra) e un'ombra interna luminosa (`inset 0 1px 1px rgba(255,255,255,0.45)`) per dare spessore tridimensionale.
- **Sfondo obbligatorio:** Il vetro liquido vive di ciò che ha dietro. Inserisci sempre uno sfondo ricco (mesh gradient dinamici, fotografie o elementi colorati in movimento) affinché la rifrazione sia visibile.

#### 2. Geometria e Gerarchia
- **Forme concentriche:** Usa raggi di curvatura generosi e concentrici rispetto al contenitore esterno (es. pillole `9999px` per bottoni/tab bar, `36px–45px` per card e sheet).
- **Galleggiamento (Floating Chrome):** Barra di navigazione, controlli e modali devono fluttuare staccati dai bordi dello schermo con margini evidenti, lasciando scorrere il contenuto sotto di essi.
- **Solo sui controlli, mai sui contenuti:** Applica il Liquid Glass a layer funzionali (toolbar, bottoni, widget, badge), mai al testo lungo o al corpo principale della pagina.

#### 3. Fisica e Micro-interazioni
- **Comportamento fluido:** Al passaggio del mouse o al tocco (`:hover`, `:active`), gli elementi devono reagire come gocce d'acqua: leggero effetto lente (`scale(1.03)`), intensificazione del riflesso speculare e transizioni elastiche (`cubic-bezier(0.34, 1.56, 0.64, 1)`).
- **Morphing:** Quando più controlli sono vicini, favorisci animazioni in cui le superfici sembrano fondersi o separarsi fluidamente.

#### 4. Leggibilità e Accessibilità
- Garantisci sempre un contrasto WCAG AA per testi e icone sopra il vetro: usa ombre portate ultra-morbide dietro il testo o adatta dinamicamente la tinta del vetro (chiara/scura) in base alla luminosità dello sfondo sottostante.



## Memo
Per killare processo:
` taskkill /F /IM pirlauncher.exe /T `
