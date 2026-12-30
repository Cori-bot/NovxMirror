import { useCallback, useEffect, useRef, useState } from 'react';
import logo from '../assets/novx-logo.svg';
import { Select } from './Select';
import { getBridge } from '../lib/bridge';
import { useAppStore } from '../store/app';
import { useSettingsStore } from '../store/settings';
import { useT } from '../i18n/useT';
import type { Locale, VideoProfile } from '../types';

const LANGS: Array<{ value: Locale; label: string; greeting: string }> = [
  { value: 'fr', label: 'Français', greeting: 'Bonjour' },
  { value: 'en', label: 'English', greeting: 'Hello' },
  { value: 'de', label: 'Deutsch', greeting: 'Hallo' },
];

const PROFILES: VideoProfile[] = ['1080p60', '4k30', '4k60', '1080p120', '1080p30'];

const FOCUSABLE_SELECTOR =
  'button:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])';

export function OnboardingModal() {
  const t = useT();
  const isOpen = useAppStore((s) => s.onboardingOpen);
  const setOnboardingOpen = useAppStore((s) => s.setOnboardingOpen);
  const settings = useSettingsStore((s) => s.settings);
  const setSettings = useSettingsStore((s) => s.setSettings);

  const [step, setStep] = useState<'language' | 'setup'>('language');
  const [name, setName] = useState(settings?.name ?? 'NOVX Mirror');
  const [profile, setProfile] = useState<VideoProfile>(settings?.videoProfile ?? '1080p60');
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    prevFocusRef.current = document.activeElement as HTMLElement | null;
    setStep('language');
    setName(settings?.name ?? 'NOVX Mirror');
    setProfile(settings?.videoProfile ?? '1080p60');
    return () => {
      prevFocusRef.current?.focus();
    };
  }, [isOpen, settings?.name, settings?.videoProfile]);

  useEffect(() => {
    if (!isOpen) return;
    const first = dialogRef.current?.querySelector<HTMLElement>(FOCUSABLE_SELECTOR);
    first?.focus();
  }, [isOpen, step]);

  const dismiss = useCallback(() => {
    if (!settings) return;
    const next = { ...settings, firstLaunch: false };
    setSettings(next);
    setOnboardingOpen(false);
    void getBridge().saveSettings(next);
  }, [settings, setOnboardingOpen, setSettings]);

  useEffect(() => {
    if (!isOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        dismiss();
        return;
      }
      if (e.key === 'Tab' && dialogRef.current) {
        const nodes = Array.from(dialogRef.current.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR));
        if (nodes.length === 0) return;
        const first = nodes[0];
        const last = nodes[nodes.length - 1];
        if (!first || !last) return;
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [dismiss, isOpen]);

  if (!isOpen || !settings) return null;

  const pickLanguage = (locale: Locale) => {
    const next = { ...settings, locale };
    setSettings(next);
    void getBridge().saveSettings(next);
    setStep('setup');
  };

  const finish = () => {
    const cleanName = name.trim().slice(0, 32) || 'NOVX Mirror';
    const next = {
      ...settings,
      name: cleanName,
      videoProfile: profile,
      firstLaunch: false,
    };
    setSettings(next);
    setOnboardingOpen(false);
    void getBridge().saveSettings(next);
  };

  return (
    <div className="novx-backdrop" role="dialog" aria-modal="true" aria-labelledby="onboarding-title">
      <div ref={dialogRef} className="novx-dialog">
        <div className="novx-toolbar-group novx-spread novx-mb-16">
          <div className="novx-brand">
            <img src={logo} alt="" aria-hidden="true" width={18} height={18} />
            <span className="novx-brand-name">{t.appName}</span>
          </div>
          <span className="novx-row-hint">{step === 'language' ? '1 / 2' : '2 / 2'}</span>
        </div>

        {step === 'language' ? (
          <>
            <h2 id="onboarding-title" className="novx-status-title">
              {t.onboarding.stepLanguageTitle}
            </h2>
            <p className="novx-status-sub">{t.onboarding.stepLanguageSub}</p>
            <div className="novx-mt-12">
              {LANGS.map((lang) => (
                <button
                  key={lang.value}
                  type="button"
                  onClick={() => pickLanguage(lang.value)}
                  className="novx-btn novx-choice"
                >
                  <span>{lang.label}</span>
                  <span className="novx-choice-sub">{lang.greeting}</span>
                </button>
              ))}
            </div>
            <button type="button" onClick={dismiss} className="novx-btn novx-quiet novx-mt-12">
              {t.onboarding.skip}
            </button>
          </>
        ) : (
          <>
            <h2 id="onboarding-title" className="novx-status-title">
              {t.onboarding.stepSetupTitle}
            </h2>
            <p className="novx-status-sub">{t.onboarding.stepSetupSub}</p>
            <div className="novx-rows is-stack">
              <div className="novx-row">
                <label id="onb-name-label" htmlFor="onb-name" className="novx-row-label">
                  {t.onboarding.nameLabel}
                </label>
                <input
                  id="onb-name"
                  type="text"
                  maxLength={32}
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') finish();
                  }}
                  className="novx-field"
                />
              </div>
              <div className="novx-row">
                <label id="onb-profile-label" htmlFor="onb-profile" className="novx-row-label">
                  {t.onboarding.profileLabel}
                </label>
                <Select<VideoProfile>
                  id="onb-profile"
                  ariaLabelledBy="onb-profile-label"
                  value={profile}
                  options={PROFILES.map((item) => ({
                    value: item,
                    label: t.settings.profiles[item],
                  }))}
                  onChange={setProfile}
                />
              </div>
            </div>
            <div className="novx-toolbar-group novx-spread novx-mt-16">
              <button type="button" onClick={() => setStep('language')} className="novx-btn novx-quiet">
                {t.onboarding.back}
              </button>
              <button type="button" onClick={finish} className="novx-btn novx-primary">
                {t.onboarding.finish}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
