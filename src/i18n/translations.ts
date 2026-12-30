import type { Locale } from '../types';

export interface Translations {
  appName: string;
  nav: {
    home: string;
    settings: string;
    diagnostics: string;
  };
  titlebar: {
    minimize: string;
    maximize: string;
    close: string;
    quit: string;
    toggleTheme: string;
    openCaptures: string;
  };
  status: {
    stopped: { label: string; sub: string };
    starting: { label: string; sub: string };
    waiting: { label: string; sub: string };
    connected: { label: string; sub: string };
    error: { label: string; sub: string };
  };
  home: {
    startAction: string;
    stopAction: string;
    guideTitle: string;
    guideStep: string;
    startFirst: string;
    adjustOffset: string;
    receiverLabel: string;
    profileLabel: string;
    syncLabel: string;
    syncNtp: string;
    syncLowLatency: string;
    actions: {
      record: string;
      recordStop: string;
      screenshot: string;
      fullscreen: string;
      exitFullscreen: string;
      pin: string;
      pinned: string;
      resetFit: string;
    };
    avSyncBar: {
      title: string;
      hint: string;
      reset: string;
      early: string;
      late: string;
    };
    engineMissingTitle: string;
    engineMissingDesc: string;
  };
  stats: {
    live: string;
    duration: string;
    resolution: string;
    fps: string;
    bandwidth: string;
    latency: string;
    loss: string;
    codec: string;
    audioSync: string;
    audioOff: string;
    unknown: string;
  };
  settings: {
    receiverSection: string;
    receiverSectionSub: string;
    receiverName: string;
    receiverNameHint: string;
    videoProfile: string;
    videoProfileHint: string;
    profiles: {
      '1080p30': string;
      '1080p60': string;
      '4k30': string;
      '4k60': string;
      '1080p120': string;
    };
    h265: string;
    h265Hint: string;
    decoder: string;
    decoderHint: string;
    decoders: {
      d3d11: string;
      d3d12: string;
      nvidia: string;
      videotoolbox: string;
      software: string;
    };
    audioSection: string;
    audioSectionSub: string;
    audioEnabled: string;
    audioEnabledHint: string;
    avSyncMode: string;
    avSyncModeHint: string;
    avSyncModes: {
      sync: string;
      lowLatency: string;
    };
    audioOffset: string;
    audioOffsetHint: string;
    audioSink: string;
    audioSinkHint: string;
    audioSinks: {
      wasapi2: string;
      coreAudio: string;
      wasapi: string;
      directSound: string;
      system: string;
    };
    displaySection: string;
    displaySectionSub: string;
    monitor: string;
    monitorHint: string;
    monitorPrimary: string;
    fullscreenOnConnect: string;
    fullscreenOnConnectHint: string;
    borderless: string;
    borderlessHint: string;
    alwaysOnTop: string;
    alwaysOnTopHint: string;
    connectBehavior: string;
    connectBehaviorHint: string;
    connectKeep: string;
    connectHide: string;
    networkSection: string;
    networkSectionSub: string;
    networkAdapter: string;
    networkAdapterHint: string;
    networkAuto: string;
    pinEnabled: string;
    pinEnabledHint: string;
    pinCode: string;
    pinCodeHint: string;
    pinInactive: string;
    restartConfirm: string;
    restartNow: string;
    appSection: string;
    appSectionSub: string;
    theme: string;
    themeLight: string;
    themeDark: string;
    themeMidnight: string;
    language: string;
    capturesFolder: string;
    capturesChoose: string;
    capturesDefault: string;
    capturesOpen: string;
    ecoTray: string;
    ecoTrayHint: string;
    minimizeToTray: string;
    minimizeToTrayHint: string;
    autoStartReceiver: string;
    autoStartReceiverHint: string;
    launchAtLogin: string;
    launchAtLoginHint: string;
    shortcuts: string;
    shortcutsHint: string;
    shortcutsCreate: string;
    saved: string;
    restarted: string;
    stopRecordingFirst: string;
    shortcutsOk: string;
    shortcutsFail: string;
  };
  diagnostics: {
    title: string;
    subtitle: string;
    debugToggle: string;
    copy: string;
    copied: string;
    copyFailed: string;
    clear: string;
    searchPlaceholder: string;
    empty: string;
    emptyFilter: string;
    logList: string;
    debugLevel: string;
    debugRestart: string;
    filters: {
      all: string;
      info: string;
      warn: string;
      error: string;
    };
    summary: {
      engine: string;
      platform: string;
      sync: string;
      network: string;
      ready: string;
      missing: string;
    };
  };
  onboarding: {
    stepLanguageTitle: string;
    stepLanguageSub: string;
    stepSetupTitle: string;
    stepSetupSub: string;
    nameLabel: string;
    profileLabel: string;
    back: string;
    finish: string;
    skip: string;
  };
  toasts: {
    screenshotSaved: string;
    recordingSaved: string;
    recordingFailed: string;
    screenshotFailed: string;
    actionFailed: string;
    openFolder: string;
  };
  common: {
    dismiss: string;
    cancel: string;
    version: string;
    ecoActive: string;
  };
}

export const TRANSLATIONS: Record<Locale, Translations> = {
  fr: {
    appName: 'NOVX Mirror',
    nav: {
      home: 'Accueil',
      settings: 'Paramètres',
      diagnostics: 'Diagnostic',
    },
    titlebar: {
      minimize: 'Réduire',
      maximize: 'Agrandir / Restaurer',
      close: 'Masquer dans le tray',
      quit: 'Quitter',
      toggleTheme: 'Changer de thème',
      openCaptures: 'Ouvrir le dossier captures',
    },
    status: {
      stopped: {
        label: 'Récepteur arrêté',
        sub: 'Cliquez pour activer la réception AirPlay sur votre réseau local',
      },
      starting: {
        label: 'Initialisation…',
        sub: 'Démarrage du moteur natif AirPlay & mDNS',
      },
      waiting: {
        label: 'Prêt pour AirPlay',
        sub: 'Visible dans Recopie de l’écran sur iPhone, iPad et Mac',
      },
      connected: {
        label: 'Session active',
        sub: 'Recopie matérielle basse latence en cours',
      },
      error: {
        label: 'Erreur moteur',
        sub: 'Consultez l’onglet Diagnostic pour les détails',
      },
    },
    home: {
      startAction: 'Démarrer le récepteur AirPlay',
      stopAction: 'Arrêter le récepteur AirPlay',
      guideTitle: 'Connexion rapide',
      guideStep: 'Centre de contrôle → Recopie de l’écran →',
      startFirst: 'Démarrez le récepteur d’abord.',
      adjustOffset: 'Régler le décalage',
      receiverLabel: 'Nom AirPlay',
      profileLabel: 'Profil vidéo',
      syncLabel: 'Synchro A/V',
      syncNtp: 'NTP synchronisé',
      syncLowLatency: 'Basse latence',
      actions: {
        record: 'Enregistrer',
        recordStop: 'Arrêter REC',
        screenshot: 'Capture',
        fullscreen: 'Plein écran',
        exitFullscreen: 'Fenêtré',
        pin: 'Épingler',
        pinned: 'Épinglé',
        resetFit: 'Recadrer',
      },
      avSyncBar: {
        title: 'Recalage audio en direct',
        hint: 'Ajustez sans couper la session si vous percevez un décalage son/image',
        reset: '0 ms',
        early: 'Avancer son',
        late: 'Retarder son',
      },
      engineMissingTitle: 'Moteur natif uxplay-core manquant',
      engineMissingDesc:
        'Compilez ou déployez uxplay-core dans resources/bin pour activer la réception AirPlay.',
    },
    stats: {
      live: 'EN DIRECT',
      duration: 'Durée',
      resolution: 'Résolution',
      fps: 'Images/s',
      bandwidth: 'Débit',
      latency: 'Latence Wi-Fi',
      loss: 'Pertes',
      codec: 'Codec',
      audioSync: 'Synchro A/V',
      audioOff: 'Coupé',
      unknown: '—',
    },
    settings: {
      receiverSection: 'Récepteur & Vidéo',
      receiverSectionSub: 'Qualité du flux négocié avec l’iPhone et décodage GPU natif.',
      receiverName: 'Nom du récepteur',
      receiverNameHint: 'Nom affiché dans Recopie de l’écran',
      videoProfile: 'Profil vidéo',
      videoProfileHint: 'Résolution et fréquence cibles annoncées à iOS',
      profiles: {
        '1080p30': '1080p · 30 fps',
        '1080p60': '1080p · 60 fps',
        '4k30': '4K UHD · 30 fps (Haute précision)',
        '4k60': '4K UHD · 60 fps',
        '1080p120': '1080p · 120 fps (ProMotion)',
      },
      h265: 'Activer H.265 (HEVC)',
      h265Hint: 'Meilleure netteté en 4K et bande passante réduite',
      decoder: 'Décodeur vidéo matériel',
      decoderHint: 'Décodage GPU zéro-copie adapté à votre carte graphique',
      decoders: {
        d3d11: 'Direct3D 11 (AMD / Intel / NVIDIA)',
        d3d12: 'Direct3D 12 (DXVA)',
        nvidia: 'NVIDIA NVDEC',
        videotoolbox: 'Apple VideoToolbox (GPU)',
        software: 'Software (repli CPU)',
      },
      audioSection: 'Audio & Synchronisation A/V',
      audioSectionSub:
        'Élimine le décalage son grâce à l’horloge NTP, au flush RTSP et au buffer basse latence.',
      audioEnabled: 'Recevoir l’audio',
      audioEnabledHint: 'Diffuse le son de l’iPhone sur le PC/Mac et dans les MP4 enregistrés',
      avSyncMode: 'Mode de synchronisation',
      avSyncModeHint: 'NTP maintient lèvres et image alignées sur la durée',
      avSyncModes: {
        sync: 'Synchronisé NTP',
        lowLatency: 'Latence minimale (Jeux / réactivité)',
      },
      audioOffset: 'Décalage fin A/V',
      audioOffsetHint: 'Négatif avance le son · Positif retarde le son (appliqué en direct)',
      audioSink: 'Sortie audio moteur',
      audioSinkHint: 'WASAPI2 basse latence sur Windows, CoreAudio sur macOS',
      audioSinks: {
        wasapi2: 'WASAPI2 basse latence',
        coreAudio: 'CoreAudio basse latence',
        wasapi: 'WASAPI classique',
        directSound: 'DirectSound (Compatibilité)',
        system: 'Auto (système)',
      },
      displaySection: 'Fenêtre miroir & Écran',
      displaySectionSub: 'Comportement de la fenêtre vidéo native (ratio verrouillé sans bandes noires).',
      monitor: 'Écran de destination',
      monitorHint: 'Moniteur utilisé à l’ouverture du miroir',
      monitorPrimary: 'Écran principal (Auto)',
      fullscreenOnConnect: 'Plein écran automatique',
      fullscreenOnConnectHint: 'Passe le miroir en plein écran dès la connexion',
      borderless: 'Mode sans bordure',
      borderlessHint: 'Supprime la barre de titre sur la fenêtre vidéo',
      alwaysOnTop: 'Toujours au-dessus',
      alwaysOnTopHint: 'Épingle la fenêtre miroir devant les autres applications',
      connectBehavior: 'Tableau de bord à la connexion',
      connectBehaviorHint: 'Action appliquée à cette fenêtre quand un iPhone se connecte',
      connectKeep: 'Garder ouvert (afficher les stats)',
      connectHide: 'Masquer dans le tray (Éco)',
      networkSection: 'Réseau & Sécurité',
      networkSectionSub: 'Épinglage de carte réseau et contrôle d’accès par code PIN.',
      networkAdapter: 'Carte réseau dédiée',
      networkAdapterHint: 'Limite l’annonce AirPlay à une seule interface (utile avec VPN)',
      networkAuto: 'Automatique (toutes les interfaces)',
      pinEnabled: 'Protéger par code PIN',
      pinEnabledHint: 'Exige un code 4 chiffres lors de la connexion AirPlay',
      pinCode: 'Code PIN (4 chiffres)',
      pinCodeHint: 'Saisissez exactement 4 chiffres',
      pinInactive: 'Le code n’est pas actif',
      restartConfirm: 'Redémarrer le récepteur maintenant ?',
      restartNow: 'Redémarrer',
      appSection: 'Application & Performance',
      appSectionSub: 'Thème, empreinte mémoire minimale et intégration système.',
      theme: 'Apparence',
      themeLight: 'Clair',
      themeDark: 'Sombre',
      themeMidnight: 'Minuit',
      language: 'Langue',
      capturesFolder: 'Dossier captures & MP4',
      capturesChoose: 'Choisir',
      capturesDefault: 'Défaut',
      capturesOpen: 'Ouvrir',
      ecoTray: 'Mode Éco-Tray',
      ecoTrayHint: 'Décharge complètement la WebView lorsque la fenêtre est réduite dans le tray',
      minimizeToTray: 'Fermer vers le tray',
      minimizeToTrayHint: 'Fermer cette fenêtre garde le récepteur AirPlay actif en arrière-plan',
      autoStartReceiver: 'Démarrer le récepteur au lancement',
      autoStartReceiverHint: 'Prêt à recevoir votre iPhone dès l’ouverture de NOVX',
      launchAtLogin: 'Lancer au démarrage du système',
      launchAtLoginHint: 'Ouvre NOVX automatiquement à la connexion Windows/macOS',
      shortcuts: 'Raccourcis Windows',
      shortcutsHint: 'Crée les raccourcis Bureau et Menu Démarrer avec le logo NOVX',
      shortcutsCreate: 'Créer les raccourcis',
      saved: 'Réglages enregistrés',
      restarted: 'Récepteur redémarré avec les nouveaux réglages',
      stopRecordingFirst: 'Arrêtez l’enregistrement avant de modifier ce réglage',
      shortcutsOk: 'Raccourcis Bureau et Menu Démarrer créés',
      shortcutsFail: 'Impossible de créer les raccourcis',
    },
    diagnostics: {
      title: 'Diagnostic & Journaux moteur',
      subtitle: 'Suivi temps réel de uxplay-core, GStreamer et synchronisation A/V.',
      debugToggle: 'Logs détaillés (-d)',
      copy: 'Copier',
      copied: 'Copié',
      copyFailed: 'Impossible de copier',
      clear: 'Effacer',
      searchPlaceholder: 'Filtrer les logs…',
      empty: 'Aucun journal pour le moment. Démarrez le récepteur pour observer le moteur.',
      emptyFilter: 'Aucune ligne pour ce filtre',
      logList: 'Journal',
      debugLevel: 'debug',
      debugRestart: 'Les logs détaillés redémarrent le récepteur.',
      filters: {
        all: 'Tous',
        info: 'Info',
        warn: 'Avert.',
        error: 'Erreurs',
      },
      summary: {
        engine: 'Moteur natif',
        platform: 'Plateforme',
        sync: 'Sync audio',
        network: 'Réseau',
        ready: 'Disponible',
        missing: 'Introuvable',
      },
    },
    onboarding: {
      stepLanguageTitle: 'Bienvenue sur NOVX Mirror v3',
      stepLanguageSub: 'Choisissez votre langue · Choose your language · Sprache wählen',
      stepSetupTitle: 'Configurez votre récepteur',
      stepSetupSub: 'Prêt en quelques secondes — aucune installation Bonjour requise.',
      nameLabel: 'Nom visible sur votre iPhone',
      profileLabel: 'Qualité vidéo par défaut',
      back: 'Retour',
      finish: 'Commencer',
      skip: 'Passer',
    },
    toasts: {
      screenshotSaved: 'Capture PNG enregistrée',
      recordingSaved: 'Vidéo MP4 + audio enregistrée',
      recordingFailed: 'Échec de l’enregistrement',
      screenshotFailed: 'Échec de la capture d’écran',
      actionFailed: 'Action impossible',
      openFolder: 'Ouvrir le dossier',
    },
    common: {
      dismiss: 'Fermer',
      cancel: 'Annuler',
      version: 'v3',
      ecoActive: 'Éco-Tray',
    },
  },
  en: {
    appName: 'NOVX Mirror',
    nav: {
      home: 'Home',
      settings: 'Settings',
      diagnostics: 'Diagnostics',
    },
    titlebar: {
      minimize: 'Minimize',
      maximize: 'Maximize / Restore',
      close: 'Hide to tray',
      quit: 'Quit',
      toggleTheme: 'Switch theme',
      openCaptures: 'Open captures folder',
    },
    status: {
      stopped: {
        label: 'Receiver stopped',
        sub: 'Click to enable AirPlay mirroring on your local network',
      },
      starting: {
        label: 'Starting…',
        sub: 'Initializing native AirPlay & mDNS engine',
      },
      waiting: {
        label: 'Ready for AirPlay',
        sub: 'Visible in Screen Mirroring on iPhone, iPad, and Mac',
      },
      connected: {
        label: 'Live session',
        sub: 'Hardware low-latency mirroring active',
      },
      error: {
        label: 'Engine error',
        sub: 'Open Diagnostics for details',
      },
    },
    home: {
      startAction: 'Start AirPlay receiver',
      stopAction: 'Stop AirPlay receiver',
      guideTitle: 'Quick connect',
      guideStep: 'Control Center → Screen Mirroring →',
      startFirst: 'Start the receiver first.',
      adjustOffset: 'Adjust offset',
      receiverLabel: 'AirPlay name',
      profileLabel: 'Video profile',
      syncLabel: 'A/V Sync',
      syncNtp: 'NTP locked',
      syncLowLatency: 'Low latency',
      actions: {
        record: 'Record',
        recordStop: 'Stop REC',
        screenshot: 'Screenshot',
        fullscreen: 'Fullscreen',
        exitFullscreen: 'Windowed',
        pin: 'Pin',
        pinned: 'Pinned',
        resetFit: 'Refit',
      },
      avSyncBar: {
        title: 'Live audio lip-sync trim',
        hint: 'Fine-tune audio timing instantly without dropping your mirroring session',
        reset: '0 ms',
        early: 'Earlier audio',
        late: 'Delay audio',
      },
      engineMissingTitle: 'Native uxplay-core engine missing',
      engineMissingDesc: 'Build or deploy uxplay-core into resources/bin to enable AirPlay.',
    },
    stats: {
      live: 'LIVE',
      duration: 'Duration',
      resolution: 'Resolution',
      fps: 'Framerate',
      bandwidth: 'Bitrate',
      latency: 'Wi-Fi RTT',
      loss: 'Packet loss',
      codec: 'Codec',
      audioSync: 'A/V Sync',
      audioOff: 'Muted',
      unknown: '—',
    },
    settings: {
      receiverSection: 'Receiver & Video',
      receiverSectionSub: 'Stream profile negotiated with iOS and native GPU decoding.',
      receiverName: 'Receiver name',
      receiverNameHint: 'Shown in Screen Mirroring on Apple devices',
      videoProfile: 'Video profile',
      videoProfileHint: 'Target resolution and framerate advertised to iOS',
      profiles: {
        '1080p30': '1080p · 30 fps',
        '1080p60': '1080p · 60 fps',
        '4k30': '4K UHD · 30 fps (Crisp detail)',
        '4k60': '4K UHD · 60 fps',
        '1080p120': '1080p · 120 fps (ProMotion)',
      },
      h265: 'Enable H.265 (HEVC)',
      h265Hint: 'Sharper 4K streams at lower Wi-Fi bandwidth',
      decoder: 'Hardware video decoder',
      decoderHint: 'Zero-copy GPU decode matched to your graphics driver',
      decoders: {
        d3d11: 'Direct3D 11 (AMD / Intel / NVIDIA)',
        d3d12: 'Direct3D 12 (DXVA)',
        nvidia: 'NVIDIA NVDEC',
        videotoolbox: 'Apple VideoToolbox (GPU)',
        software: 'Software (CPU fallback)',
      },
      audioSection: 'Audio & A/V Sync',
      audioSectionSub:
        'Prevents lip-sync drift with NTP clock locking, RTSP flush, and bounded low-latency buffers.',
      audioEnabled: 'Enable audio',
      audioEnabledHint: 'Play iPhone audio on this computer and include it in MP4 recordings',
      avSyncMode: 'Sync mode',
      avSyncModeHint: 'NTP keeps audio and video locked over long sessions',
      avSyncModes: {
        sync: 'NTP synchronized',
        lowLatency: 'Ultra low latency (Gaming)',
      },
      audioOffset: 'Fine A/V offset',
      audioOffsetHint: 'Negative advances audio · Positive delays audio (applied live)',
      audioSink: 'Audio output backend',
      audioSinkHint: 'WASAPI2 low latency on Windows, CoreAudio on macOS',
      audioSinks: {
        wasapi2: 'WASAPI2 low latency',
        coreAudio: 'CoreAudio low latency',
        wasapi: 'WASAPI',
        directSound: 'DirectSound (compatibility)',
        system: 'Auto (system)',
      },
      displaySection: 'Mirror Window & Display',
      displaySectionSub: 'Native video window behavior with aspect-locked sizing and zero black bars.',
      monitor: 'Target display',
      monitorHint: 'Monitor where the mirror window opens',
      monitorPrimary: 'Primary display (Auto)',
      fullscreenOnConnect: 'Auto fullscreen on connect',
      fullscreenOnConnectHint: 'Switch the mirror window to fullscreen immediately on connect',
      borderless: 'Borderless mirror window',
      borderlessHint: 'Remove title bar and chrome from the video window',
      alwaysOnTop: 'Always on top',
      alwaysOnTopHint: 'Keep the mirror window above other apps',
      connectBehavior: 'Dashboard on connect',
      connectBehaviorHint: 'What this control window does when an iPhone connects',
      connectKeep: 'Keep open (show live telemetry)',
      connectHide: 'Hide to tray (Eco mode)',
      networkSection: 'Network & Security',
      networkSectionSub: 'Pin AirPlay to a specific LAN/Wi-Fi adapter and protect with a PIN.',
      networkAdapter: 'Dedicated network adapter',
      networkAdapterHint: 'Restrict AirPlay & mDNS to one interface (helpful alongside VPNs)',
      networkAuto: 'Automatic (all interfaces)',
      pinEnabled: 'Require 4-digit PIN',
      pinEnabledHint: 'Prompt connecting devices for a fixed 4-digit PIN',
      pinCode: 'PIN code (4 digits)',
      pinCodeHint: 'Enter exactly 4 numeric digits',
      pinInactive: 'The code is not active',
      restartConfirm: 'Restart the receiver now?',
      restartNow: 'Restart',
      appSection: 'Application & Performance',
      appSectionSub: 'Appearance, low memory footprint, and OS integration.',
      theme: 'Appearance',
      themeLight: 'Light',
      themeDark: 'Dark',
      themeMidnight: 'Midnight',
      language: 'Language',
      capturesFolder: 'Captures & MP4 folder',
      capturesChoose: 'Choose',
      capturesDefault: 'Default',
      capturesOpen: 'Open',
      ecoTray: 'Eco-Tray mode',
      ecoTrayHint: 'Fully unloads the WebView when hidden to tray for minimal memory usage',
      minimizeToTray: 'Close to system tray',
      minimizeToTrayHint: 'Closing this window keeps AirPlay running quietly in the background',
      autoStartReceiver: 'Start receiver on launch',
      autoStartReceiverHint: 'Be ready for Screen Mirroring as soon as NOVX opens',
      launchAtLogin: 'Launch at system login',
      launchAtLoginHint: 'Start NOVX automatically when you sign in',
      shortcuts: 'Windows shortcuts',
      shortcutsHint: 'Create Desktop and Start Menu shortcuts with the NOVX icon',
      shortcutsCreate: 'Create shortcuts',
      saved: 'Settings saved',
      restarted: 'Receiver restarted with updated settings',
      stopRecordingFirst: 'Stop recording before changing this receiver setting',
      shortcutsOk: 'Desktop & Start Menu shortcuts created',
      shortcutsFail: 'Could not create shortcuts',
    },
    diagnostics: {
      title: 'Diagnostics & Engine Logs',
      subtitle: 'Live telemetry from uxplay-core, GStreamer, and A/V clock synchronization.',
      debugToggle: 'Verbose logs (-d)',
      copy: 'Copy',
      copied: 'Copied',
      copyFailed: 'Could not copy',
      clear: 'Clear',
      searchPlaceholder: 'Filter logs…',
      empty: 'No log entries yet. Start the receiver to inspect live engine output.',
      emptyFilter: 'No lines for this filter',
      logList: 'Log',
      debugLevel: 'debug',
      debugRestart: 'Verbose logs restart the receiver.',
      filters: {
        all: 'All',
        info: 'Info',
        warn: 'Warn',
        error: 'Errors',
      },
      summary: {
        engine: 'Native engine',
        platform: 'Platform',
        sync: 'Audio sync',
        network: 'Network',
        ready: 'Ready',
        missing: 'Missing',
      },
    },
    onboarding: {
      stepLanguageTitle: 'Welcome to NOVX Mirror v3',
      stepLanguageSub: 'Choose your language · Choisissez votre langue · Sprache wählen',
      stepSetupTitle: 'Set up your receiver',
      stepSetupSub: 'Ready in seconds — no Apple Bonjour installation needed.',
      nameLabel: 'Receiver name on your iPhone',
      profileLabel: 'Default video quality',
      back: 'Back',
      finish: 'Get started',
      skip: 'Skip',
    },
    toasts: {
      screenshotSaved: 'PNG screenshot saved',
      recordingSaved: 'MP4 video + audio saved',
      recordingFailed: 'Recording failed',
      screenshotFailed: 'Screenshot capture failed',
      actionFailed: 'Action failed',
      openFolder: 'Open folder',
    },
    common: {
      dismiss: 'Dismiss',
      cancel: 'Cancel',
      version: 'v3',
      ecoActive: 'Eco-Tray',
    },
  },
  de: {
    appName: 'NOVX Mirror',
    nav: {
      home: 'Start',
      settings: 'Einstellungen',
      diagnostics: 'Diagnose',
    },
    titlebar: {
      minimize: 'Minimieren',
      maximize: 'Maximieren / Wiederherstellen',
      close: 'In den Infobereich ausblenden',
      quit: 'Beenden',
      toggleTheme: 'Design wechseln',
      openCaptures: 'Aufnahmeordner öffnen',
    },
    status: {
      stopped: {
        label: 'Empfänger gestoppt',
        sub: 'Klicken, um AirPlay im lokalen Netzwerk zu starten',
      },
      starting: {
        label: 'Wird gestartet…',
        sub: 'Nativer AirPlay- & mDNS-Engine-Start',
      },
      waiting: {
        label: 'Bereit für AirPlay',
        sub: 'Sichtbar in Bildschirmspiegelung auf iPhone, iPad & Mac',
      },
      connected: {
        label: 'Sitzung aktiv',
        sub: 'Hardware-Spiegelung mit geringer Latenz läuft',
      },
      error: {
        label: 'Engine-Fehler',
        sub: 'Siehe Diagnose für Details',
      },
    },
    home: {
      startAction: 'AirPlay-Empfänger starten',
      stopAction: 'AirPlay-Empfänger stoppen',
      guideTitle: 'Schnellverbindung',
      guideStep: 'Kontrollzentrum → Bildschirmspiegelung →',
      startFirst: 'Starten Sie zuerst den Empfänger.',
      adjustOffset: 'Versatz einstellen',
      receiverLabel: 'AirPlay-Name',
      profileLabel: 'Videoprofil',
      syncLabel: 'A/V-Sync',
      syncNtp: 'NTP synchron',
      syncLowLatency: 'Niedrige Latenz',
      actions: {
        record: 'Aufnehmen',
        recordStop: 'REC stoppen',
        screenshot: 'Screenshot',
        fullscreen: 'Vollbild',
        exitFullscreen: 'Fenster',
        pin: 'Anheften',
        pinned: 'Angeheftet',
        resetFit: 'Anpassen',
      },
      avSyncBar: {
        title: 'Live-Audio-Feinabgleich',
        hint: 'Ohne Neustart korrigieren, falls Ton und Bild leicht versetzt sind',
        reset: '0 ms',
        early: 'Ton früher',
        late: 'Ton verzögern',
      },
      engineMissingTitle: 'Native Engine uxplay-core fehlt',
      engineMissingDesc: 'uxplay-core in resources/bin bereitstellen, um AirPlay zu nutzen.',
    },
    stats: {
      live: 'LIVE',
      duration: 'Dauer',
      resolution: 'Auflösung',
      fps: 'Bildrate',
      bandwidth: 'Bitrate',
      latency: 'WLAN-RTT',
      loss: 'Verlust',
      codec: 'Codec',
      audioSync: 'A/V-Sync',
      audioOff: 'Aus',
      unknown: '—',
    },
    settings: {
      receiverSection: 'Empfänger & Video',
      receiverSectionSub: 'Mit iOS ausgehandeltes Videoprofil und natives GPU-Decoding.',
      receiverName: 'Empfängername',
      receiverNameHint: 'Sichtbar in der Bildschirmspiegelung',
      videoProfile: 'Videoprofil',
      videoProfileHint: 'Zielauflösung und Bildrate für iOS',
      profiles: {
        '1080p30': '1080p · 30 fps',
        '1080p60': '1080p · 60 fps',
        '4k30': '4K UHD · 30 fps (Scharf)',
        '4k60': '4K UHD · 60 fps',
        '1080p120': '1080p · 120 fps (ProMotion)',
      },
      h265: 'H.265 (HEVC) aktivieren',
      h265Hint: 'Bessere 4K-Qualität bei geringerer WLAN-Last',
      decoder: 'Hardware-Videodecoder',
      decoderHint: 'Zero-Copy-GPU-Decoding passend zu deinem Treiber',
      decoders: {
        d3d11: 'Direct3D 11 (AMD / Intel / NVIDIA)',
        d3d12: 'Direct3D 12 (DXVA)',
        nvidia: 'NVIDIA NVDEC',
        videotoolbox: 'Apple VideoToolbox (GPU)',
        software: 'Software (CPU)',
      },
      audioSection: 'Audio & A/V-Synchronisation',
      audioSectionSub:
        'Verhindert Tonversatz durch NTP-Takt, RTSP-Flush und begrenzte Latenzpuffer.',
      audioEnabled: 'Audio aktivieren',
      audioEnabledHint: 'iPhone-Ton abspielen und in MP4-Aufnahmen einbetten',
      avSyncMode: 'Synchronisationsmodus',
      avSyncModeHint: 'NTP hält Bild und Ton dauerhaft synchron',
      avSyncModes: {
        sync: 'NTP-synchronisiert',
        lowLatency: 'Minimale Latenz (Gaming)',
      },
      audioOffset: 'Feinabgleich A/V',
      audioOffsetHint: 'Negativ zieht Ton vor · Positiv verzögert Ton (live)',
      audioSink: 'Audio-Ausgabe',
      audioSinkHint: 'WASAPI2 niedrige Latenz unter Windows, CoreAudio unter macOS',
      audioSinks: {
        wasapi2: 'WASAPI2 niedrige Latenz',
        coreAudio: 'CoreAudio niedrige Latenz',
        wasapi: 'WASAPI',
        directSound: 'DirectSound (Kompatibilität)',
        system: 'Auto (System)',
      },
      displaySection: 'Spiegelfenster & Bildschirm',
      displaySectionSub: 'Natives Videofenster mit festem Seitenverhältnis ohne schwarze Balken.',
      monitor: 'Zielbildschirm',
      monitorHint: 'Monitor für das Spiegelfenster',
      monitorPrimary: 'Hauptbildschirm (Auto)',
      fullscreenOnConnect: 'Vollbild bei Verbindung',
      fullscreenOnConnectHint: 'Spiegelfenster direkt im Vollbild öffnen',
      borderless: 'Rahmenloses Fenster',
      borderlessHint: 'Titelleiste im Videofenster ausblenden',
      alwaysOnTop: 'Immer im Vordergrund',
      alwaysOnTopHint: 'Videofenster über anderen Apps halten',
      connectBehavior: 'Dashboard bei Verbindung',
      connectBehaviorHint: 'Verhalten dieses Fensters bei eingehender Verbindung',
      connectKeep: 'Geöffnet lassen (Live-Stats)',
      connectHide: 'In den Tray ausblenden (Öko)',
      networkSection: 'Netzwerk & Sicherheit',
      networkSectionSub: 'Netzwerkadapter festlegen und Verbindung per PIN schützen.',
      networkAdapter: 'Netzwerkadapter',
      networkAdapterHint: 'AirPlay & mDNS auf eine Schnittstelle begrenzen',
      networkAuto: 'Automatisch (alle Schnittstellen)',
      pinEnabled: '4-stellige PIN verlangen',
      pinEnabledHint: 'Erfordert PIN-Eingabe beim Verbinden',
      pinCode: 'PIN-Code (4 Ziffern)',
      pinCodeHint: 'Genau 4 Ziffern eingeben',
      pinInactive: 'Der Code ist nicht aktiv',
      restartConfirm: 'Empfänger jetzt neu starten?',
      restartNow: 'Neu starten',
      appSection: 'Anwendung & Leistung',
      appSectionSub: 'Design, minimaler Speicherverbrauch und Systemintegration.',
      theme: 'Erscheinungsbild',
      themeLight: 'Hell',
      themeDark: 'Dunkel',
      themeMidnight: 'Mitternacht',
      language: 'Sprache',
      capturesFolder: 'Aufnahmen-Ordner',
      capturesChoose: 'Wählen',
      capturesDefault: 'Standard',
      capturesOpen: 'Öffnen',
      ecoTray: 'Öko-Tray-Modus',
      ecoTrayHint: 'Entlädt die WebView im Hintergrund komplett',
      minimizeToTray: 'In den Tray schließen',
      minimizeToTrayHint: 'Empfänger bleibt beim Schließen aktiv',
      autoStartReceiver: 'Empfänger beim Start aktivieren',
      autoStartReceiverHint: 'Sofort bereit beim Öffnen von NOVX',
      launchAtLogin: 'Bei Systemanmeldung starten',
      launchAtLoginHint: 'NOVX automatisch beim Login öffnen',
      shortcuts: 'Windows-Verknüpfungen',
      shortcutsHint: 'Desktop- und Startmenü-Verknüpfung erstellen',
      shortcutsCreate: 'Verknüpfungen erstellen',
      saved: 'Einstellungen gespeichert',
      restarted: 'Empfänger mit neuen Einstellungen neu gestartet',
      stopRecordingFirst: 'Aufnahme erst beenden, um diese Einstellung zu ändern',
      shortcutsOk: 'Desktop- & Startmenü-Verknüpfungen erstellt',
      shortcutsFail: 'Verknüpfungen konnten nicht erstellt werden',
    },
    diagnostics: {
      title: 'Diagnose & Engine-Logs',
      subtitle: 'Live-Ausgabe von uxplay-core, GStreamer und A/V-Taktung.',
      debugToggle: 'Debug-Logs (-d)',
      copy: 'Kopieren',
      copied: 'Kopiert',
      copyFailed: 'Kopieren nicht möglich',
      clear: 'Leeren',
      searchPlaceholder: 'Logs durchsuchen…',
      empty: 'Noch keine Einträge. Starte den Empfänger für Live-Logs.',
      emptyFilter: 'Keine Zeile für diesen Filter',
      logList: 'Protokoll',
      debugLevel: 'debug',
      debugRestart: 'Ausführliche Logs starten den Empfänger neu.',
      filters: {
        all: 'Alle',
        info: 'Info',
        warn: 'Warn.',
        error: 'Fehler',
      },
      summary: {
        engine: 'Native Engine',
        platform: 'Plattform',
        sync: 'Audio-Sync',
        network: 'Netzwerk',
        ready: 'Bereit',
        missing: 'Fehlt',
      },
    },
    onboarding: {
      stepLanguageTitle: 'Willkommen bei NOVX Mirror v3',
      stepLanguageSub: 'Sprache wählen · Choose your language · Choisissez votre langue',
      stepSetupTitle: 'Empfänger einrichten',
      stepSetupSub: 'Sofort einsatzbereit — kein Apple Bonjour erforderlich.',
      nameLabel: 'Empfängername auf deinem iPhone',
      profileLabel: 'Standard-Videoqualität',
      back: 'Zurück',
      finish: 'Starten',
      skip: 'Überspringen',
    },
    toasts: {
      screenshotSaved: 'PNG-Screenshot gespeichert',
      recordingSaved: 'MP4-Video + Audio gespeichert',
      recordingFailed: 'Aufnahme fehlgeschlagen',
      screenshotFailed: 'Screenshot fehlgeschlagen',
      actionFailed: 'Aktion fehlgeschlagen',
      openFolder: 'Ordner öffnen',
    },
    common: {
      dismiss: 'Schließen',
      cancel: 'Abbrechen',
      version: 'v3',
      ecoActive: 'Öko-Tray',
    },
  },
};
