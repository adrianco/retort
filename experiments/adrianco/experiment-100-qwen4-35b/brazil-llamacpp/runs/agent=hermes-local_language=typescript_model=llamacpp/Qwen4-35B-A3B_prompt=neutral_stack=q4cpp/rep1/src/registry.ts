/**
 * Canonical team registry.
 *
 * The provided datasets spell the same club many ways across files:
 *   "Palmeiras-SP" / "Palmeiras - SP" / "Palmeiras"
 *   "Vasco da Gama-RJ" / "Vasco" / "Vasco Da Gama RJ"
 *   "Atletico-MG" / "Atlético-MG" / "Atletico Mineiro" / "Atlético Mineiro - MG"
 *   "Atletico-PR" / "Athletico-PR" / "Athletico Paranaense" / "CA Parana"
 *
 * At the same time, distinct clubs share base names and MUST NOT be merged:
 *   Atletico-MG vs Atletico-PR vs Atletico-GO
 *   Flamengo-RJ vs Flamengo-PI
 *   Santos-SP vs Santos-AP
 *   Botafogo-RJ vs Botafogo-PB vs Botafogo-SP
 *   Grêmio-RS vs Grêmio Barueri vs Grêmio Anápolis
 *
 * Two lookup tables solve this:
 *  - CORE_ALIASES: unambiguous base name -> canonical club (optionally
 *    constrained to the states the club actually belongs to).
 *  - STATE_ALIASES: (core, state) pair -> canonical club, for base names that
 *    are ambiguous on their own ("atletico" + MG/PR/GO).
 *
 * Lookup order: exact (core,state) first, then core with state constraint.
 * Everything is matched on accent-folded, lowercased, punctuation-stripped
 * cores, so "Atlético-MG", "Atletico-MG" and "atletico mg" are equivalent.
 */

export interface CoreAlias {
  canonical: string;
  /**
   * States in which this bare core name refers to the canonical club.
   * `null` in the list means "no state suffix present". Omit the field to
   * accept any state (or absence of one).
   */
  states?: (string | null)[];
}

/** Unambiguous base-name aliases (keys are folded cores, no state). */
export const CORE_ALIASES: Record<string, CoreAlias> = {
  // --- Rio de Janeiro clubs ---
  flamengo: { canonical: 'Flamengo', states: [null, 'RJ'] },
  'cr flamengo': { canonical: 'Flamengo', states: [null, 'RJ'] },
  'clube de regatas do flamengo': { canonical: 'Flamengo', states: [null, 'RJ'] },
  'flamengo do piaui': { canonical: 'Flamengo (PI)' },
  'flamengo pi': { canonical: 'Flamengo (PI)' },
  fluminense: { canonical: 'Fluminense', states: [null, 'RJ'] },
  'cr fluminense': { canonical: 'Fluminense', states: [null, 'RJ'] },
  'botafogo': { canonical: 'Botafogo', states: [null, 'RJ'] },
  'botafogo rj': { canonical: 'Botafogo', states: [null, 'RJ'] },
  'botafogo fc': { canonical: 'Botafogo', states: [null, 'RJ'] },
  'botafogo pb': { canonical: 'Botafogo (PB)' },
  'botafogo sp': { canonical: 'Botafogo (SP)' },
  'vasco': { canonical: 'Vasco da Gama', states: [null, 'RJ'] },
  'vasco da gama': { canonical: 'Vasco da Gama', states: [null, 'RJ'] },
  'vasco da gama rj': { canonical: 'Vasco da Gama', states: [null, 'RJ'] },
  'club de regatas vasco da gama': { canonical: 'Vasco da Gama', states: [null, 'RJ'] },
  'vasco da gama - rj': { canonical: 'Vasco da Gama', states: [null, 'RJ'] },

  // --- São Paulo clubs ---
  'sao paulo': { canonical: 'São Paulo', states: [null, 'SP'] },
  'sao paulo fc': { canonical: 'São Paulo', states: [null, 'SP'] },
  'sao paulo paulista': { canonical: 'São Paulo', states: [null, 'SP'] },
  palmeiras: { canonical: 'Palmeiras', states: [null, 'SP'] },
  'se palmeiras': { canonical: 'Palmeiras', states: [null, 'SP'] },
  'sociedade esportiva palmeiras': { canonical: 'Palmeiras', states: [null, 'SP'] },
  corinthians: { canonical: 'Corinthians', states: [null, 'SP'] },
  'corinthians sp': { canonical: 'Corinthians', states: [null, 'SP'] },
  'sc corinthians': { canonical: 'Corinthians', states: [null, 'SP'] },
  'sport club corinthians paulista': { canonical: 'Corinthians', states: [null, 'SP'] },
  santos: { canonical: 'Santos', states: [null, 'SP'] },
  'santos fc': { canonical: 'Santos', states: [null, 'SP'] },
  'santos sp': { canonical: 'Santos', states: [null, 'SP'] },
  'santos ap': { canonical: 'Santos (AP)' },
  'santos fc ap': { canonical: 'Santos (AP)' },
  bragantino: { canonical: 'Red Bull Bragantino', states: [null, 'SP'] },
  'red bull bragantino': { canonical: 'Red Bull Bragantino', states: [null, 'SP'] },

  // --- Minas Gerais clubs ---
  'atletico mineiro': { canonical: 'Atlético Mineiro', states: [null, 'MG'] },
  'clube atletico mineiro': { canonical: 'Atlético Mineiro', states: [null, 'MG'] },
  cruzeiro: { canonical: 'Cruzeiro', states: [null, 'MG'] },
  'cruzeiro mg': { canonical: 'Cruzeiro', states: [null, 'MG'] },
  'america mineiro': { canonical: 'América-MG', states: [null, 'MG'] },
  'america fc minas gerais': { canonical: 'América-MG', states: [null, 'MG'] },
  'america mg': { canonical: 'América-MG', states: [null, 'MG'] },
  'america rn': { canonical: 'América-RN', states: [null, 'RN'] },

  // --- Paraná / Goiás ---
  'athletico paranaense': { canonical: 'Athletico Paranaense', states: [null, 'PR'] },
  'atletico paranaense': { canonical: 'Athletico Paranaense', states: [null, 'PR'] },
  'club atletico paranaense': { canonical: 'Athletico Paranaense', states: [null, 'PR'] },
  'ca parana': { canonical: 'Athletico Paranaense', states: [null, 'PR'] },
  'ca paranaense': { canonical: 'Athletico Paranaense', states: [null, 'PR'] },
  'atletico goianiense': { canonical: 'Atlético Goianiense', states: [null, 'GO'] },
  goias: { canonical: 'Goiás', states: [null, 'GO'] },
  'goias ec': { canonical: 'Goiás', states: [null, 'GO'] },
  parana: { canonical: 'Paraná Clube', states: [null, 'PR'] },
  'parana clube': { canonical: 'Paraná Clube', states: [null, 'PR'] },
  'parana pr': { canonical: 'Paraná Clube', states: [null, 'PR'] },

  // --- Rio Grande do Sul ---
  gremio: { canonical: 'Grêmio', states: [null, 'RS'] },
  'gremio rs': { canonical: 'Grêmio', states: [null, 'RS'] },
  'gremio porto alegre': { canonical: 'Grêmio', states: [null, 'RS'] },
  internacional: { canonical: 'Internacional', states: [null, 'RS'] },
  'sc internacional': { canonical: 'Internacional', states: [null, 'RS'] },
  'internacional rs': { canonical: 'Internacional', states: [null, 'RS'] },
  juventude: { canonical: 'Juventude', states: [null, 'RS'] },

  // --- Northeast ---
  bahia: { canonical: 'Bahia', states: [null, 'BA'] },
  'ecs bahia': { canonical: 'Bahia', states: [null, 'BA'] },
  vitoria: { canonical: 'Vitória', states: [null, 'BA'] },
  'vitoria ba': { canonical: 'Vitória', states: [null, 'BA'] },
  'ec vitoria': { canonical: 'Vitória', states: [null, 'BA'] },
  ceara: { canonical: 'Ceará', states: [null, 'CE'] },
  'ceara sporting club': { canonical: 'Ceará', states: [null, 'CE'] },
  'ceara sc': { canonical: 'Ceará', states: [null, 'CE'] },
  fortaleza: { canonical: 'Fortaleza', states: [null, 'CE'] },
  'fortaleza ec': { canonical: 'Fortaleza', states: [null, 'CE'] },
  sport: { canonical: 'Sport Recife', states: [null, 'PE'] },
  'sport club do recife': { canonical: 'Sport Recife', states: [null, 'PE'] },
  'sport recife': { canonical: 'Sport Recife', states: [null, 'PE'] },
  'sport pe': { canonical: 'Sport Recife', states: [null, 'PE'] },

  // --- South (non-SP) ---
  chapecoense: { canonical: 'Chapecoense', states: [null, 'SC'] },
  'chapecoense sc': { canonical: 'Chapecoense', states: [null, 'SC'] },
  chapeco: { canonical: 'Chapecoense', states: [null, 'SC'] },
  avai: { canonical: 'Avaí', states: [null, 'SC'] },
  'avai sc': { canonical: 'Avaí', states: [null, 'SC'] },
  coritiba: { canonical: 'Coritiba', states: [null, 'PR'] },
  'coritiba pr': { canonical: 'Coritiba', states: [null, 'PR'] },

  // --- Center-West / North ---
  cuiaba: { canonical: 'Cuiabá', states: [null, 'MT'] },
  'cuiaba mt': { canonical: 'Cuiabá', states: [null, 'MT'] },
};

/**
 * (core, state) aliases for base names that are ambiguous without the state.
 * Keys are `${core}|${state ?? ''}`.
 */
export const STATE_ALIASES: Record<string, string> = {
  'atletico|MG': 'Atlético Mineiro',
  'athletico|PR': 'Athletico Paranaense',
  'atletico|PR': 'Athletico Paranaense',
  'atletico|GO': 'Atlético Goianiense',
  'athletico|GO': 'Atlético Goianiense',
  'flamengo|PI': 'Flamengo (PI)',
  'santos|AP': 'Santos (AP)',
  'botafogo|PB': 'Botafogo (PB)',
  'botafogo|SP': 'Botafogo (SP)',
  'america|MG': 'América-MG',
  'america|RN': 'América-RN',
  'gremio|RS': 'Grêmio',
  'vasco|RJ': 'Vasco da Gama',
  'corinthians|SP': 'Corinthians',
  'palmeiras|SP': 'Palmeiras',
  'sao paulo|SP': 'São Paulo',
  'santos|SP': 'Santos',
  'flamengo|RJ': 'Flamengo',
  'fluminense|RJ': 'Fluminense',
  'botafogo|RJ': 'Botafogo',
};

/**
 * Canonical names of Brazilian clubs. Used to classify FIFA players whose
 * club is a Brazilian club (the FIFA database also contains same-named
 * foreign clubs, e.g. "Vitória Guimarães", which never resolve to these).
 */
export const BRAZILIAN_CLUBS: ReadonlySet<string> = new Set([
  'Flamengo',
  'Flamengo (PI)',
  'Fluminense',
  'Palmeiras',
  'Santos',
  'Santos (AP)',
  'São Paulo',
  'Corinthians',
  'Grêmio',
  'Cruzeiro',
  'Atlético Mineiro',
  'Athletico Paranaense',
  'Atlético Goianiense',
  'Vasco da Gama',
  'Botafogo',
  'Botafogo (PB)',
  'Botafogo (SP)',
  'Internacional',
  'Bahia',
  'Ceará',
  'Sport Recife',
  'Chapecoense',
  'Avaí',
  'Fortaleza',
  'Coritiba',
  'Goiás',
  'Paraná Clube',
  'Vitória',
  'América-MG',
  'América-RN',
  'Juventude',
  'Cuiabá',
  'Red Bull Bragantino',
]);

/** Source-file priority per competition, used to pick the canonical dataset. */
export const SOURCE_PRIORITY: Record<string, string[]> = {
  brasileirao: [
    'Brasileirao_Matches.csv',
    'novo_campeonato_brasileiro.csv',
    'BR-Football-Dataset.csv',
  ],
  copa_do_brasil: ['Brazilian_Cup_Matches.csv', 'BR-Football-Dataset.csv'],
  copa_libertadores: ['Libertadores_Matches.csv'],
  serie_b: ['BR-Football-Dataset.csv'],
  serie_c: ['BR-Football-Dataset.csv'],
};
