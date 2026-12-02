; Ultrafetch — installateur Windows (Inno Setup 6, version récente :
; « x64compatible » n'existe pas dans les plus anciennes).
;
; Compiler avec installer\build.ps1, qui construit le binaire puis passe la
; version lue dans Cargo.toml et l'architecture. À la main, depuis la racine :
;   cargo build --release --target x86_64-pc-windows-msvc
;   iscc /DAppVersion=0.2.0 /DArch=x64 installer\ultrafetch.iss
; et pour ARM64 :
;   cargo build --release --target aarch64-pc-windows-msvc
;   iscc /DAppVersion=0.2.0 /DArch=arm64 installer\ultrafetch.iss

#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif

; Un installateur par architecture, chacun avec le binaire natif.
#if Arch == "arm64"
  #define Triple "aarch64-pc-windows-msvc"
  #define ArchId "arm64"
#elif Arch == "x64"
  #define Triple "x86_64-pc-windows-msvc"
  #define ArchId "x64compatible"
#else
  #error Arch doit valoir x64 ou arm64
#endif
#define AppName "Ultrafetch"
#define AppExe "ultrafetch.exe"

[Setup]
; Identifiant permanent : ne jamais le changer, sinon Windows verra les
; versions suivantes comme un autre programme au lieu d'une mise à jour.
AppId={{A3C11CD5-136A-449B-99B4-D76EC808926D}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Bulls64
AppPublisherURL=https://github.com/Bulls64
AppSupportURL=https://github.com/Bulls64/ultrafetch
VersionInfoCopyright=Copyright (c) 2026 Bulls64. MIT License.
VersionInfoVersion={#AppVersion}
VersionInfoDescription={#AppName} Setup

; Par défaut, installation pour l'utilisateur courant sans droits
; administrateur ; l'assistant propose aussi l'installation pour tous.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes

; Rust ne vise plus que Windows 10 et plus récents.
ArchitecturesAllowed={#ArchId}
ArchitecturesInstallIn64BitMode={#ArchId}
MinVersion=10.0

; Prévient Explorer et les terminaux ouverts que le PATH a changé.
ChangesEnvironment=yes

UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}
SetupIconFile=..\assets\ultrafetch.ico
OutputDir=..\dist
OutputBaseFilename=ultrafetch-{#AppVersion}-windows-{#Arch}-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
french.AddToPath=Ajouter Ultrafetch au PATH (pour taper « ultrafetch » dans n'importe quel terminal)
english.AddToPath=Add Ultrafetch to PATH (to run "ultrafetch" from any terminal)
french.PathGroup=Ligne de commande :
english.PathGroup=Command line:

[Tasks]
Name: "addtopath"; Description: "{cm:AddToPath}"; GroupDescription: "{cm:PathGroup}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\{#Triple}\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
; La licence MIT demande que sa notice accompagne le programme.
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
; Le raccourci ouvre une console qui reste affichée jusqu'à Entrée.
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Code]
// Le PATH est modifié ici plutôt que dans [Registry] pour deux raisons :
// ne jamais l'ajouter en double, et pouvoir le retirer proprement à la
// désinstallation sans toucher aux autres entrées.

function EnvRoot: Integer;
begin
  if IsAdminInstallMode then
    Result := HKEY_LOCAL_MACHINE
  else
    Result := HKEY_CURRENT_USER;
end;

function EnvKey: String;
begin
  if IsAdminInstallMode then
    Result := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
  else
    Result := 'Environment';
end;

// Dossier normalisé pour la comparaison : minuscules, sans barres finales.
function NormDir(S: String): String;
begin
  Result := Lowercase(Trim(S));
  while (Length(Result) > 0) and (Result[Length(Result)] = '\') do
    Delete(Result, Length(Result), 1);
end;

// Retire et renvoie le premier élément d'une liste séparée par « ; ».
function NextItem(var Rest: String): String;
var
  P: Integer;
begin
  P := Pos(';', Rest);
  if P = 0 then
  begin
    Result := Rest;
    Rest := '';
  end
  else
  begin
    Result := Copy(Rest, 1, P - 1);
    Delete(Rest, 1, P);
  end;
end;

function PathHas(Paths, Dir: String): Boolean;
var
  Rest: String;
begin
  Result := False;
  Rest := Paths;
  while Rest <> '' do
    if NormDir(NextItem(Rest)) = NormDir(Dir) then
    begin
      Result := True;
      Exit;
    end;
end;

procedure AddToPath(Dir: String);
var
  Paths: String;
begin
  if not RegQueryStringValue(EnvRoot, EnvKey, 'Path', Paths) then
    Paths := '';
  if PathHas(Paths, Dir) then
    Exit;
  if (Paths <> '') and (Paths[Length(Paths)] <> ';') then
    Paths := Paths + ';';
  RegWriteExpandStringValue(EnvRoot, EnvKey, 'Path', Paths + Dir);
end;

procedure RemoveFromPath(Dir: String);
var
  Paths, Rest, Item, Kept: String;
  Found: Boolean;
begin
  if not RegQueryStringValue(EnvRoot, EnvKey, 'Path', Paths) then
    Exit;
  Kept := '';
  Found := False;
  Rest := Paths;
  while Rest <> '' do
  begin
    Item := NextItem(Rest);
    if NormDir(Item) = NormDir(Dir) then
      Found := True
    else if Item <> '' then
    begin
      if Kept <> '' then
        Kept := Kept + ';';
      Kept := Kept + Item;
    end;
  end;
  if Found then
    RegWriteExpandStringValue(EnvRoot, EnvKey, 'Path', Kept);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    AddToPath(ExpandConstant('{app}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  // Sans effet si l'entrée n'avait pas été ajoutée.
  if CurUninstallStep = usPostUninstall then
    RemoveFromPath(ExpandConstant('{app}'));
end;
