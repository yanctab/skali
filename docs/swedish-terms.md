# Swedish terms

The Swedish word for each term of skali's interface, so that every text file uses the same words
([ADR 0032](adr/0032-interface-language.md)). This is the one document with Swedish in it, since the
terms are its subject.

Where a note says the developer chose, the other word was weighed and turned down.

## The platform

| English | Swedish | Note |
|---|---|---|
| tile | tile | Chosen by the developer, over "ruta" and "bricka": it is skali's own word. Inflected as a common-gender loanword: en tile, tilen, tiles, tilesen. Compounds join without a hyphen: tileinställningar |
| panel | panel | Chosen by the developer, over "startsida". Inflected as a Swedish word: en panel, panelen, paneler, panelerna |
| edit view | redigeringsläge | |
| section (of the panel or the library) | avsnitt | Not "sektion", which in a club is a department, such as the football section |
| group | grupp | |
| user | användare | An account in skali |
| registered (a user) | registrerad | A user with a name and no email address: no login and no mail |
| link (a coach to a user) | koppla | The link is a "koppling" |
| member | medlem | Both of the organization and of a group |
| club (the organization) | klubb | Chosen by the developer, over "förening", as skali writes elsewhere: "Klubbkalender", "Sidor om klubben" |
| admin (a person) | administratör | Written out; the menu heading "Admin" is "Administration" |
| access (to a tile) | behörighet | "Vem får använda" where a sentence reads better. Not "åtkomst", which is the technical word |
| the public | alla | The mark on a tile is "Öppen för alla" |
| everyone (all logged-in users) | alla inloggade | So that it is not taken for the public |
| admins only | bara administratörer | |
| not permitted | saknar behörighet | |
| switched off | avstängd | |
| log in, log out | logga in, logga ut | |
| account | konto | |
| invite | bjuda in | |
| setup link | lösenordslänk | Chosen by the developer. The link is where a password is chosen, for a new account and a forgotten one. "Aktiveringslänk" fits the first only |
| password | lösenord | |
| theme | tema | |
| language | språk | |
| timezone | tidszon | |
| at (a time of day) | kl. | Before the time of a written date: "29 dec. kl. 16:16", and in a sentence that names a day and a time: "lördag kl. 14:00". Not in compact rows and lists, nor before a time on its own |
| Monday … Sunday | måndag … söndag | With a small letter inside a sentence or a date; a capital only where the day begins a heading, a line or a list item |
| General (admin page) | Allmänt | |
| audit log | händelselogg | |
| settings | inställningar | "Calendar settings" is "Kalenderinställningar" |
| save, cancel, delete, remove | spara, avbryt, radera, ta bort | "Radera" destroys; "ta bort" takes out of a list |

## The context library

| English | Swedish | Note |
|---|---|---|
| library | bibliotek | |
| source | källa | |
| context settings | biblioteksinställningar | Like "Bibliotekssök", the search page |
| crawl (verb, noun) | hämta, hämtning | The technical words ("krypa", "genomsöka") say nothing to a member |
| run history (of a crawl) | hämtningshistorik | |
| fetched (how often a section is) | hämtas | |
| set up (a source) | lägga upp | The button is "Lägg upp" |
| excludes (of a source) | undantag | |
| page | sida | |
| document | dokument | |
| upload | ladda upp | An uploaded document is "uppladdat", as a document "ändrat": the words agree with "dokument" |
| new edition (of a document) | ny utgåva | |
| preview | förhandsgranskning | |
| source address (of a document) | källans adress | |
| convert (a file to text) | omvandla | |
| search | sök | |
| stale | inaktuell | "Up to date" is "aktuell" |

## Calendar

| English | Swedish | Note |
|---|---|---|
| calendar | kalender | |
| event (any entry) | aktivitet | Chosen by the developer. It is Svenskalag's word. "Händelse" reads as something that happened; "evenemang" as a big arrangement |
| event (the kind) | övrigt | The kind for what is no match, cup or practice |
| match, game | match | One word for both |
| game schedule | matchschema | |
| cup | cup | |
| practice | träning | |
| kind (of an event) | typ | |
| list, day, week, month (views) | lista, dag, vecka, månad | |
| view (noun) | vy | |
| today, previous, next | i dag, föregående, nästa | |
| all day | heldag | |
| filter | filter | |
| season | säsong | The names `VT-26` and `HT-26` stay |
| home team, away team | hemmalag, bortalag | |
| series | serie | |
| gathering | samling | As the calendar's own descriptions write it |
| venue | plats | |
| home venues | hemmaplaner | Also in counts: "1 hemmaplan", "3 hemmaplaner" |
| cancelled | inställd | |
| scheduled | planerad | An event's status, beside "inställd" |
| sync (verb, noun) | synka, synkning | Shorter than "synkronisera", and common |
| sync date | synkdatum | No page shows one today |
| sync log | synklogg | |
| synced, failed, stopped (a run) | synkad, misslyckad, stoppad | After a sync: "Synkningen är klar." |
| skipped | hoppades över | |
| team suffix | lagtillägg | |
| cup words, practice words | cupord, träningsord | The words that mark an event as a cup or a practice |
| weekend post | helginlägg | "Inlägg" is what the mail of today calls it |
| post picture, post text | inläggsbild, inläggstext | |
| game line (template) | matchrad | Chosen by the developer, over "matrad" |
| day heading | dagrubrik | |
| weight (of a font): regular, semibold, bold | tjocklek: normal, halvfet, fet | |
| team chips | lagmärken | |
| panel behind the list | bakgrundsruta | Chosen by the developer: "panel" is skali's word for the start page, and "platta" was turned down |
| opacity | opacitet | Chosen by the developer, over "täckning". 0 % is no background panel |
| switch | reglage | |
| standard layout | standardlayout | |
| background | bakgrundsbild | |
| template | mall | |

## Clashes and requests

The words of the kit's marks on a game (`frontend/kit/src/texts`), accepted by the developer.

| English | Swedish | Note |
|---|---|---|
| clash | krock | Two games at the same time for the same people |
| tight | snävt | Too little time between two games |
| same cup | samma cup | Two games in one cup, the mildest |
| no coach | ingen ledare | "Ledare", as for coach above |
| same day in different halls | samma dag i olika hallar | A box that narrows the game schedule |
| draft (a request) | utkast | |
| requested | begärd | |
| in progress | pågår | |
| accepted | godkänd | |
| declined | avböjd | |
| to review | att granska | |
| moves to (a new time) | flyttas till | Before the new time of an accepted request |
| remove (a pick) | ta bort | On a chip: "Ta bort Ann" |
| set aside (a clash) | lägga åt sidan | Proposed, not yet accepted by the developer. What is set aside is "lagd åt sidan" |

## Teams

| English | Swedish | Note |
|---|---|---|
| team | lag | |
| pair (a calendar team with a team) | koppla | An unpaired one is "okopplat", as "link" is "koppla" |
| coach | ledare | Chosen by the developer. See below |
| practice times | träningstider | |
| hall | hall | |
| weekday | veckodag | |
| team list | laglista | |
| heading (on a team's page) | rubrik | |
| delisted | saknas i laglistan | Says what happened; there is no good single word |
| added by hand | tillagd för hand | |

**Coach.** The Teams page lists under "Coaches" everyone that stands under the headings the admin
names, which by default are "Tränare", "Assisterande tränare", "Coacher" and "Ledare".

- **ledare** (chosen): the Swedish word for all adults who lead a team, team managers included,
  so the list is never wrong. Each person's own role is still shown as the website writes it.
- **tränare** (turned down): the closer translation of "coach", and what most visitors look for. It is wrong for
  a team manager who stands in the same list.

## Mail

| English | Swedish | Note |
|---|---|---|
| mail (a message) | mejl | Chosen by the developer. "E-post" is kept for the address and the system: "e-postadress" |
| email address | e-postadress | |
| mail server | e-postserver | The system, so "e-post", not "mejl": "Spara e-postservern" |
| weekly mail | veckoutskick | |
| send, send now | skicka, skicka nu | |
| sending (noun) | utskick | |
| day to send | utskicksdag | The day of the week the weekly mail goes out |
| sender | avsändare | |
| recipient | mottagare | |
| subject | ämne | |
| attachment | bilaga | |
