import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  type Snapshot,
  combinedNotes,
  detectStack,
  parseManifest,
  parseStrings,
  playDeclarationNeeded,
  purposeStringEmpty,
  readAab,
  readBuilds,
  readIpa,
  readProject,
  runChecks,
} from '../src/index.js';

const fixture = (name: string) => fileURLToPath(new URL(`./fixtures/${name}`, import.meta.url));
const clock = () => new Date('2026-11-28T00:00:00Z');
const keys = (snap: Snapshot | undefined) => snap?.permissions.map((p) => `${p.key}@${p.locale}`);

describe('detectStack', () => {
  it('tells the stacks apart from files on disk', async () => {
    expect((await detectStack(fixture('expo-static'))).stack).toBe('expo');
    expect((await detectStack(fixture('swift-app'))).stack).toBe('swift');
    expect((await detectStack(fixture('kotlin-app'))).stack).toBe('kotlin');
    expect((await detectStack(fixture('flutter-app'))).stack).toBe('flutter');
    expect((await detectStack(fixture('not-an-app'))).stack).toBe('unknown');
  });
});

describe('readProject', () => {
  it('fails with a clear note when the folder is not an app', async () => {
    const read = await readProject(fixture('not-an-app'), { clock });
    expect(read.status).toBe('failed');
    expect(read.snapshots).toEqual([]);
    expect(read.notes[0]).toMatch(/No app project found/);
  });

  it('reads app.json as partial when Expo is not installed', async () => {
    const read = await readProject(fixture('expo-static'), { clock });
    expect(read.status).toBe('partial');
    expect(read.notes.join(' ')).toMatch(/Config plugins didn't run/);
    expect(read.app).toEqual({
      name: 'glimpsed',
      stack: 'expo',
      iosBundleId: 'com.example.glimpsed',
      androidPackage: 'com.example.glimpsed',
    });
    expect(read.stores).toEqual(['ios', 'android', 'both']);

    const ios = read.snapshots.find((s) => s.store === 'ios');
    expect(ios).toMatchObject({ level: 'project', version: '1.4.0', build: '82' });
    expect(ios?.sdks).toEqual(['@sentry/react-native']);
    expect(keys(ios)).toEqual([
      'NSCameraUsageDescription@en',
      'NSPhotoLibraryUsageDescription@en',
      'NSPhotoLibraryUsageDescription@ja',
    ]);

    const android = read.snapshots.find((s) => s.store === 'android');
    expect(android?.build).toBe('41');
    // RECORD_AUDIO is listed but blocked.
    expect(keys(android)).toEqual([
      'android.permission.CAMERA@en',
      'android.permission.READ_MEDIA_IMAGES@en',
    ]);
  });

  it('uses the plugin-resolved config when Expo introspection runs', async () => {
    const read = await readProject(fixture('expo-static'), {
      clock,
      introspect: async () => ({
        slug: 'glimpsed',
        platforms: ['ios'],
        ios: { infoPlist: { NSPhotoLibraryUsageDescription: 'What the user wrote' } },
        _internal: {
          modResults: {
            // A config plugin overwrote the text: this is what the build will contain.
            ios: {
              infoPlist: {
                NSPhotoLibraryUsageDescription: 'Allow $(PRODUCT_NAME) to access your photos',
              },
            },
            android: {
              manifest: {
                manifest: {
                  'uses-permission': [
                    { $: { 'android:name': 'android.permission.READ_MEDIA_IMAGES' } },
                    {
                      $: { 'android:name': 'android.permission.READ_SMS', 'tools:node': 'remove' },
                    },
                  ],
                },
              },
            },
          },
        },
      }),
    });
    expect(read.status).toBe('ok');
    expect(read.stores).toEqual(['ios']);
    expect(read.snapshots).toHaveLength(1);
    expect(read.snapshots[0]?.permissions[0]?.purpose).toBe(
      'Allow $(PRODUCT_NAME) to access your photos',
    );

    const result = runChecks(read.snapshots);
    expect(result.findings.map((f) => f.id)).toContain(
      'AP-R03:ios:NSPhotoLibraryUsageDescription:en',
    );
  });

  it('reads Info.plist, pbxproj build settings and .lproj strings for Swift', async () => {
    const read = await readProject(fixture('swift-app'), { clock });
    expect(read.status).toBe('ok');
    expect(read.app).toMatchObject({ stack: 'swift', iosBundleId: 'com.example.sidestep' });
    expect(read.stores).toEqual(['ios']);
    const ios = read.snapshots[0];
    expect(ios).toMatchObject({ store: 'ios', version: '2.1', build: '7' });
    expect(keys(ios)).toEqual([
      'NSCameraUsageDescription@en',
      'NSCameraUsageDescription@ja',
      'NSLocationWhenInUseUsageDescription@en',
      'NSMicrophoneUsageDescription@en',
    ]);

    const ids = runChecks(read.snapshots).findings.map((f) => f.id);
    expect(ids).toEqual([
      'AP-030:ios:NSMicrophoneUsageDescription:en',
      'AP-R03:ios:NSLocationWhenInUseUsageDescription:en',
    ]);
  });

  it('reads the main AndroidManifest and Gradle for Kotlin, skipping debug and removed entries', async () => {
    const read = await readProject(fixture('kotlin-app'), { clock });
    expect(read.app).toMatchObject({ stack: 'kotlin', androidPackage: 'com.example.kot' });
    expect(read.snapshots[0]).toMatchObject({ store: 'android', version: '1.2', build: '12' });
    expect(keys(read.snapshots[0])).toEqual([
      'android.permission.INTERNET@en',
      'android.permission.READ_MEDIA_IMAGES@en',
    ]);
    const result = runChecks(read.snapshots);
    expect(result.findings.map((f) => [f.id, f.severity])).toEqual([
      ['AN-012:android:android.permission.READ_MEDIA_IMAGES', 'warning'],
    ]);
    // Warnings alone don't fail the run.
    expect(result.exitCode).toBe(0);

    // With the app's stores, iOS rules don't apply to an Android-only app: not listed as "not run".
    const scoped = runChecks(read.snapshots, undefined, { stores: read.stores });
    expect(scoped.notRun).toEqual([]);
    expect(scoped.rulesRun).toBe(1);
  });
});

describe('parsers', () => {
  it('parses .strings with comments and escapes', () => {
    expect(parseStrings('/* c */\n"A" = "say \\"hi\\"";\n// x\nB = "two";')).toEqual([
      ['A', 'say "hi"'],
      ['B', 'two'],
    ]);
  });

  it('parses manifest permissions, removals and the package', () => {
    const xml = `<manifest package="com.x"><uses-permission android:name="a.B"/>
      <uses-permission-sdk-23 android:name="a.C"/><uses-permission android:name="a.D" tools:node="remove"/></manifest>`;
    expect(parseManifest(xml)).toEqual({
      declared: ['a.B', 'a.C'],
      removed: ['a.D'],
      pkg: 'com.x',
    });
  });
});

const snap = (store: 'ios' | 'android', permissions: Snapshot['permissions']): Snapshot => ({
  app: 'x',
  store,
  level: 'project',
  permissions,
  sdks: [],
  capturedAt: '2026-11-28T00:00:00Z',
});

describe('AP-030 empty purpose string', () => {
  it('passes when every purpose string has text', () => {
    expect(
      purposeStringEmpty.run({
        snapshots: [
          snap('ios', [
            { key: 'NSCameraUsageDescription', purpose: 'Scan receipts', locale: 'en' },
          ]),
        ],
      }),
    ).toEqual([]);
  });

  it('blocks an empty or blank purpose string', () => {
    const findings = purposeStringEmpty.run({
      snapshots: [snap('ios', [{ key: 'NSCameraUsageDescription', purpose: '  ', locale: 'ja' }])],
    });
    expect(findings).toMatchObject([
      {
        id: 'AP-030:ios:NSCameraUsageDescription:ja',
        severity: 'blocker',
        title: 'NSCameraUsageDescription is empty (ja)',
      },
    ]);
  });
});

describe('AN-012 Play declaration', () => {
  it('passes for ordinary permissions', () => {
    expect(
      playDeclarationNeeded.run({
        snapshots: [snap('android', [{ key: 'android.permission.CAMERA', locale: 'en' }])],
      }),
    ).toEqual([]);
  });

  it('warns for a permission that needs a declaration', () => {
    const findings = playDeclarationNeeded.run({
      snapshots: [
        snap('android', [{ key: 'android.permission.ACCESS_BACKGROUND_LOCATION', locale: 'en' }]),
      ],
    });
    expect(findings).toMatchObject([
      {
        id: 'AN-012:android:android.permission.ACCESS_BACKGROUND_LOCATION',
        severity: 'warning',
        title: 'ACCESS_BACKGROUND_LOCATION needs Play\'s "Location permissions" declaration',
      },
    ]);
  });
});

describe('AP-R03 generic purpose strings', () => {
  const generic = (purpose: string) =>
    runChecks(
      [snap('ios', [{ key: 'NSCalendarsUsageDescription', purpose, locale: 'en' }])],
      undefined,
      {
        stores: ['ios'],
      },
    ).findings.map((f) => f.ruleId);

  it("flags Expo plugin defaults beyond photos (expo-calendar's)", () => {
    expect(generic('Allow $(PRODUCT_NAME) to access your calendars')).toEqual(['AP-R03']);
    expect(generic('Allow $(PRODUCT_NAME) to access your reminders')).toEqual(['AP-R03']);
    expect(generic('App needs bluetooth access')).toEqual(['AP-R03']);
  });

  it('passes a string that says what the data is for', () => {
    expect(
      generic('Adds your trip dates to your calendar so you get a reminder before you leave.'),
    ).toEqual([]);
  });
});

describe('build readers', () => {
  // Made with plutil and aapt2 by fixtures/build-sources/make.sh: the formats Xcode and Gradle ship.
  it('reads an .ipa: binary Info.plist, compiled .lproj strings, Expo runtime', async () => {
    const ipa = await readIpa(fixture('expo-static/glimpsed.ipa'));
    expect(ipa).toMatchObject({
      id: 'com.example.glimpsed',
      version: '1.4.0',
      build: '82',
      runtimeVersion: '1.4.0',
    });
    expect(ipa.permissions.map((p) => `${p.key}@${p.locale}`)).toEqual([
      'NSCameraUsageDescription@en',
      'NSPhotoLibraryUsageDescription@en',
      'NSPhotoLibraryUsageDescription@ja',
    ]);
  });

  it("reads an .aab's protobuf manifest, including permissions libraries merged in", async () => {
    const aab = await readAab(fixture('expo-static/app-release.aab'));
    expect(aab).toMatchObject({ id: 'com.example.glimpsed', version: '1.4.0', build: '41' });
    expect(aab.permissions.map((p) => p.key)).toContain('android.permission.READ_MEDIA_VIDEO');
  });

  it('finds the builds in the project and compares them with it', async () => {
    const project = await readProject(fixture('expo-static'), { clock });
    const builds = await readBuilds(project.dir, project.app, { clock });
    expect(builds.snapshots.map((s) => `${s.store}:${s.level}:${s.build}`)).toEqual([
      'ios:submitted-build:82',
      'android:submitted-build:41',
    ]);
    const ids = runChecks([...project.snapshots, ...builds.snapshots], undefined, {
      stores: project.stores,
    }).findings.map((f) => f.id);
    // The build's photo text differs from app.json (AP-031) and is generic (AP-R03);
    // a library added READ_MEDIA_VIDEO, which needs Play's declaration (AN-012).
    expect(ids).toContain('AP-031:ios:NSPhotoLibraryUsageDescription:en');
    expect(ids).toContain('AP-R03:ios:NSPhotoLibraryUsageDescription:en');
    expect(ids).toContain('AN-012:android:android.permission.READ_MEDIA_VIDEO');
    // The Japanese text matches the project, so no drift there.
    expect(ids).not.toContain('AP-031:ios:NSPhotoLibraryUsageDescription:ja');
    // Once the .aab is read, the "libraries can add permissions" hint is dropped.
    const notes = combinedNotes(project.notes, builds);
    expect(notes.some((n) => n.startsWith('Libraries can add Android permissions'))).toBe(false);
    expect(notes.filter((n) => n.startsWith('Read '))).toHaveLength(2);
  });

  it("skips a build from another app, and notes a file it can't read", async () => {
    const other = await readBuilds(
      fixture('expo-static'),
      { name: 'x', stack: 'expo', iosBundleId: 'com.other.app' },
      {
        clock,
        autoFind: false,
        ipa: fixture('expo-static/glimpsed.ipa'),
      },
    );
    expect(other.snapshots).toEqual([]);
    expect(other.notes[0]).toMatch(/Skipped .*com\.example\.glimpsed.*com\.other\.app/);

    const broken = await readBuilds(
      fixture('expo-static'),
      { name: 'x', stack: 'expo' },
      {
        autoFind: false,
        aab: fixture('expo-static/app.json'),
      },
    );
    expect(broken.snapshots).toEqual([]);
    expect(broken.notes[0]).toMatch(/Couldn't read/);
    // A build passed by name that can't be read is an error, so the run can't pass without it.
    expect(broken.errors).toHaveLength(1);
    expect(broken.errors[0]).toMatch(/Couldn't read/);

    const missing = await readBuilds(
      fixture('expo-static'),
      { name: 'x', stack: 'expo' },
      { autoFind: false, ipa: fixture('expo-static/does-not-exist.ipa') },
    );
    expect(missing.errors).toHaveLength(1);
  });
});
