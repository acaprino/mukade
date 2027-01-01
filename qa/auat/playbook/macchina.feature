# language: it
@apart @fresh
Funzionalità: Mouse vero

  Scenario: M-201 Ingrandire e ripristinare la finestra con il mouse vero
    Dato Mukade in una finestra non ingrandita
    Quando faccio clic con il mouse vero su Ingrandisci
    Allora la finestra riempie lo schermo
    Quando faccio clic con il mouse vero su Ripristina
    Allora la finestra torna larga come prima
