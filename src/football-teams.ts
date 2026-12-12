// Premier League table snapshot, 12 December 2026. Manchester United is an additional option.
// Swatches represent traditional home colours, with approximate on-screen shades.
export const footballTeams = [
  ['Arsenal', [['Red', '#db172f'], ['White', '#fff']]],
  ['Manchester City', [['Sky blue', '#6cabdd'], ['White', '#fff']]],
  ['Liverpool', [['Red', '#c8102e']]],
  ['Brentford', [['Red', '#e30613'], ['White', '#fff'], ['Black', '#181818']]],
  ['Brighton & Hove Albion', [['Blue', '#0057b8'], ['White', '#fff']]],
  ['Leeds United', [['White', '#fff'], ['Blue', '#1d428a'], ['Yellow', '#ffcd00']]],
  ['Chelsea', [['Royal blue', '#034694'], ['White', '#fff']]],
  ['AFC Bournemouth', [['Red', '#da291c'], ['Black', '#181818']]],
  ['Newcastle United', [['Black', '#181818'], ['White', '#fff']]],
  ['Hull City', [['Amber', '#f5a12d'], ['Black', '#181818']]],
  ['Manchester United', [['Red', '#da291c'], ['White', '#fff'], ['Black', '#181818']]],
] as const;

export const isSportTelefon = (name: string) => /telefon/i.test(name) && /sport/i.test(name);
