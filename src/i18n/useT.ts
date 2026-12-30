import { useSettingsStore } from '../store/settings';
import { TRANSLATIONS, type Translations } from './translations';

export function useT(): Translations {
  const locale = useSettingsStore((s) => s.settings?.locale ?? 'fr');
  return TRANSLATIONS[locale];
}
