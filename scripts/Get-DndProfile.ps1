# Read the Windows "Do not disturb" profile that Pungkas uses.
#
#   powershell -ExecutionPolicy Bypass -File .\scripts\Get-DndProfile.ps1
#
# Prints one of:
#   Microsoft.QuietHoursProfile.Unrestricted   (off)
#   Microsoft.QuietHoursProfile.PriorityOnly   (Do not disturb)
#   Microsoft.QuietHoursProfile.AlarmsOnly     (alarms only)
#
# Uses the same undocumented COM class as the app: CLSID
# f53321fa-34f8-4b7f-b9a3-361877cb94cf, interface 6bff4732-81ec-4ffb-ae67-b6c1bc29631f.
# Read-only. Safe to run at any time. Windows PowerShell 5.1.

$ErrorActionPreference = "Stop"

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

[ComImport, Guid("6bff4732-81ec-4ffb-ae67-b6c1bc29631f"),
 InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IQuietHoursSettings
{
    [PreserveSig] int get_UserSelectedProfile([MarshalAs(UnmanagedType.LPWStr)] out string id);
    [PreserveSig] int put_UserSelectedProfile([MarshalAs(UnmanagedType.LPWStr)] string id);
}

public static class DndProbe
{
    public static string Current()
    {
        var type = Type.GetTypeFromCLSID(new Guid("f53321fa-34f8-4b7f-b9a3-361877cb94cf"));
        var settings = (IQuietHoursSettings)Activator.CreateInstance(type);
        string id;
        int hr = settings.get_UserSelectedProfile(out id);
        if (hr != 0) Marshal.ThrowExceptionForHR(hr);
        return id;
    }
}
'@

[DndProbe]::Current()
