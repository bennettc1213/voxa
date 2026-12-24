const fs = require('fs');
const path = require('path');
const ResEdit = require('resedit');

module.exports = async function afterPack(context) {
  if (context.electronPlatformName !== 'win32') return;
  const appInfo = context.packager.appInfo;
  const exePath = path.join(context.appOutDir, `${appInfo.productFilename}.exe`);
  const iconPath = path.join(context.packager.projectDir, 'build', 'icon.ico');
  if (!fs.existsSync(exePath) || !fs.existsSync(iconPath)) return;

  const exe = ResEdit.NtExecutable.from(fs.readFileSync(exePath), { ignoreCert: true });
  const res = ResEdit.NtExecutableResource.from(exe);

  const iconFile = ResEdit.Data.IconFile.from(fs.readFileSync(iconPath));
  const groups = ResEdit.Resource.IconGroupEntry.fromEntries(res.entries);
  const groupId = groups.length ? groups[0].id : 1;
  const groupLang = groups.length ? groups[0].lang : 1033;
  ResEdit.Resource.IconGroupEntry.replaceIconsForResource(
    res.entries,
    groupId,
    groupLang,
    iconFile.icons.map(item => item.data)
  );

  const viList = ResEdit.Resource.VersionInfo.fromEntries(res.entries);
  if (viList.length) {
    const vi = viList[0];
    const langs = vi.getAllLanguagesForStringValues();
    const langObj = langs.length ? langs[0] : { lang: 1033, codepage: 1200 };
    const [maj = 1, min = 0, pat = 0] = String(appInfo.version || '1.0.0').split('.').map(n => parseInt(n, 10) || 0);
    vi.setFileVersion(maj, min, pat, 0, langObj.lang);
    vi.setProductVersion(maj, min, pat, 0, langObj.lang);
    vi.setStringValues(langObj, {
      ProductName: appInfo.productName,
      FileDescription: appInfo.description || appInfo.productName,
      CompanyName: appInfo.companyName || appInfo.productName,
      InternalName: appInfo.productFilename,
      OriginalFilename: `${appInfo.productFilename}.exe`
    });
    vi.outputToResourceEntries(res.entries);
  }

  res.outputResource(exe);
  fs.writeFileSync(exePath, Buffer.from(exe.generate()));
};
