import type { Rule } from './contracts.js';
import type { Finding } from './model.js';

/**
 * AP-031: the purpose string in the build differs from the project.
 * Usually a config plugin default overwrote the text you wrote (expo-media-library does this).
 */
export const purposeStringDrift: Rule = {
  id: 'AP-031',
  title: 'Purpose string in the build differs from the project',
  stores: ['ios'],
  needs: ['project', 'submitted-build'],
  kind: 'deterministic',
  run({ snapshots }) {
    const findings: Finding[] = [];
    for (const build of snapshots.filter((s) => s.level === 'submitted-build')) {
      const project = snapshots.find((s) => s.level === 'project' && s.store === build.store);
      if (!project) continue;
      for (const perm of build.permissions) {
        const expected = project.permissions.find(
          (p) => p.key === perm.key && p.locale === perm.locale,
        );
        if (!expected?.purpose || sameAfterBuildSettings(expected.purpose, perm.purpose)) continue;
        findings.push({
          id: `AP-031:${build.store}:${perm.key}:${perm.locale}`,
          ruleId: 'AP-031',
          severity: 'blocker',
          store: build.store,
          level: 'submitted-build',
          title: `${build.build ? `Build ${build.build}` : 'The build'} has a different ${perm.key} than your project`,
          closesWhen: 'A new build reaches the store with the project text',
          state: 'open',
          source: 'deterministic',
        });
      }
    }
    return findings;
  },
};

const BUILD_SETTING = /\$\([^)]*\)|\$\{[^}]*\}/;

/**
 * True when the build's text is the project's text with Xcode build settings like
 * $(PRODUCT_NAME) filled in. The project keeps the placeholder; the built Info.plist doesn't.
 */
export function sameAfterBuildSettings(project: string, built: string | undefined): boolean {
  if (built === undefined) return false;
  if (project === built) return true;
  if (!BUILD_SETTING.test(project)) return false;
  const pattern = project
    .split(BUILD_SETTING)
    .map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
    .join('.+?');
  return new RegExp(`^${pattern}$`, 's').test(built);
}

/** Words that name a permission without saying what it is for. */
const RESOURCE =
  '(photos?|photo library|camera|microphone|location|contacts|calendars?|reminders|bluetooth|motion(?: (?:and|&) fitness)?(?: activity)?|speech recognition|media library|music|health data|face id|home data|local network)';
const GENERIC_PURPOSE = new RegExp(
  `^(allow\\s+.*\\s+to\\s+)?access\\s+(your\\s+)?${RESOURCE}\\.?$|needs?\\s+(access to (your\\s+)?)?${RESOURCE}(\\s+access)?\\.?$`,
  'i',
);

/**
 * AP-R03 (learned from an Inkly 5.1.1(ii) rejection): purpose strings must say what the data is for.
 */
export const purposeStringStatesUse: Rule = {
  id: 'AP-R03',
  title: 'Purpose strings say what the data is for',
  stores: ['ios'],
  /** Any iOS level: the generic text is wrong wherever it appears. */
  needs: [],
  kind: 'deterministic',
  run({ snapshots }) {
    const findings: Finding[] = [];
    for (const snap of snapshots.filter((s) => s.store === 'ios')) {
      for (const perm of snap.permissions) {
        const text = perm.purpose?.replace(/\$\(PRODUCT_NAME\)/g, 'the app').trim();
        if (!text || !GENERIC_PURPOSE.test(text)) continue;
        findings.push({
          id: `AP-R03:${snap.store}:${perm.key}:${perm.locale}`,
          ruleId: 'AP-R03',
          severity: 'blocker',
          store: snap.store,
          level: snap.level,
          title: `${perm.key} names the permission, not the purpose`,
          closesWhen: 'The purpose string says what the app does with the data',
          state: 'open',
          source: 'deterministic',
        });
      }
    }
    return findings;
  },
};

/**
 * AP-030: a purpose string exists but is empty. App Review rejects it (5.1.1) and the upload
 * can fail with ITMS-90683.
 */
export const purposeStringEmpty: Rule = {
  id: 'AP-030',
  title: 'Purpose strings are not empty',
  stores: ['ios'],
  needs: [],
  kind: 'deterministic',
  run({ snapshots }) {
    const findings: Finding[] = [];
    for (const snap of snapshots.filter((s) => s.store === 'ios')) {
      for (const perm of snap.permissions) {
        if (perm.purpose === undefined || perm.purpose.trim() !== '') continue;
        findings.push({
          id: `AP-030:${snap.store}:${perm.key}:${perm.locale}`,
          ruleId: 'AP-030',
          severity: 'blocker',
          store: snap.store,
          level: snap.level,
          title: `${perm.key} is empty${perm.locale === 'en' ? '' : ` (${perm.locale})`}`,
          closesWhen: 'The purpose string says what the app does with the data',
          state: 'open',
          source: 'deterministic',
        });
      }
    }
    return findings;
  },
};

/** Android permissions Google Play only allows after a Play Console declaration. */
export const PLAY_DECLARATIONS: Record<string, string> = {
  'android.permission.READ_MEDIA_IMAGES': 'Photo and video permissions',
  'android.permission.READ_MEDIA_VIDEO': 'Photo and video permissions',
  'android.permission.ACCESS_BACKGROUND_LOCATION': 'Location permissions',
  'android.permission.READ_SMS': 'SMS and Call Log permissions',
  'android.permission.SEND_SMS': 'SMS and Call Log permissions',
  'android.permission.RECEIVE_SMS': 'SMS and Call Log permissions',
  'android.permission.RECEIVE_MMS': 'SMS and Call Log permissions',
  'android.permission.READ_CALL_LOG': 'SMS and Call Log permissions',
  'android.permission.WRITE_CALL_LOG': 'SMS and Call Log permissions',
  'android.permission.PROCESS_OUTGOING_CALLS': 'SMS and Call Log permissions',
  'android.permission.MANAGE_EXTERNAL_STORAGE': 'All files access',
  'android.permission.QUERY_ALL_PACKAGES': 'Package visibility (QUERY_ALL_PACKAGES)',
  'android.permission.REQUEST_INSTALL_PACKAGES': 'Request install packages',
  'android.permission.USE_FULL_SCREEN_INTENT': 'Full-screen intent',
  'android.permission.USE_EXACT_ALARM': 'Exact alarm',
};

/**
 * AN-012: a sensitive permission needs a Play Console declaration, or Play rejects the release.
 * A warning, not a blocker: without Play data Keelmark can't see whether the declaration is filed.
 */
export const playDeclarationNeeded: Rule = {
  id: 'AN-012',
  title: 'Sensitive Android permissions have a Play Console declaration',
  stores: ['android'],
  needs: [],
  kind: 'deterministic',
  run({ snapshots }) {
    const findings: Finding[] = [];
    for (const snap of snapshots.filter((s) => s.store === 'android')) {
      for (const perm of snap.permissions) {
        const form = PLAY_DECLARATIONS[perm.key];
        if (!form) continue;
        findings.push({
          id: `AN-012:${snap.store}:${perm.key}`,
          ruleId: 'AN-012',
          severity: 'warning',
          store: snap.store,
          level: snap.level,
          title: `${perm.key.replace('android.permission.', '')} needs Play's "${form}" declaration`,
          closesWhen:
            'The declaration is approved in Play Console (App content), or the permission is removed',
          state: 'open',
          source: 'deterministic',
        });
      }
    }
    return findings;
  },
};

export const builtInRules: Rule[] = [
  purposeStringDrift,
  purposeStringStatesUse,
  purposeStringEmpty,
  playDeclarationNeeded,
];
