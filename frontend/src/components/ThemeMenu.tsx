import { useState } from 'react';
import { Monitor, Moon, Sun } from 'lucide-react';
import { setTheme, themeChoice, type ThemeChoice } from '../theme';
import { Menu } from './Menu';

const CHOICES: [ThemeChoice, string, typeof Sun][] = [['light', 'Terang', Sun], ['dark', 'Gelap', Moon], ['system', 'Ikuti sistem', Monitor]];

export function ThemeMenu({ buttonClass }: { buttonClass: string }) {
  const [choice, setChoice] = useState(themeChoice);
  const Icon = CHOICES.find(([k]) => k === choice)![2];
  return (
    <Menu buttonClass={buttonClass} ariaLabel="Tema tampilan" title="Tema tampilan" label={<Icon size={17} aria-hidden="true" />}>
      {CHOICES.map(([k, label, I]) => (
        <button type="button" role="menuitemradio" aria-checked={k === choice} key={k} onClick={() => { setTheme(k); setChoice(k); }}><I size={16} aria-hidden="true" />{label}</button>
      ))}
    </Menu>
  );
}
