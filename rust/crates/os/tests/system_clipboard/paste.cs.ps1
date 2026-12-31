# Another program that pastes the offered files into the folder of `$env:FDASH_PATHS`, as Explorer takes them:
# the list, then a stream for each file.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;

public static class Paste {
    [DllImport("ole32.dll")] static extern int OleInitialize(IntPtr reserved);
    [DllImport("ole32.dll")] static extern int OleGetClipboard(out System.Runtime.InteropServices.ComTypes.IDataObject data);
    [DllImport("ole32.dll")] static extern void ReleaseStgMedium(ref STGMEDIUM medium);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern uint RegisterClipboardFormatW(string name);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalLock(IntPtr memory);
    [DllImport("kernel32.dll")] static extern bool GlobalUnlock(IntPtr memory);

    static STGMEDIUM Get(System.Runtime.InteropServices.ComTypes.IDataObject data, string name, int index, TYMED medium) {
        var format = new FORMATETC {
            cfFormat = unchecked((short)RegisterClipboardFormatW(name)),
            dwAspect = DVASPECT.DVASPECT_CONTENT,
            lindex = index,
            tymed = medium
        };
        STGMEDIUM got;
        data.GetData(ref format, out got);
        return got;
    }

    public static void Run(string to) {
        OleInitialize(IntPtr.Zero);
        System.Runtime.InteropServices.ComTypes.IDataObject data;
        Marshal.ThrowExceptionForHR(OleGetClipboard(out data));
        var list = Get(data, "FileGroupDescriptorW", -1, TYMED.TYMED_HGLOBAL);
        var start = GlobalLock(list.unionmember);
        var count = Marshal.ReadInt32(start);
        var read = Marshal.AllocHGlobal(4);
        var buffer = new byte[1 << 20];
        for (var at = 0; at < count; at++) {
            var entry = IntPtr.Add(start, 4 + at * 592);
            var folder = (Marshal.ReadInt32(entry, 36) & 0x10) != 0;
            long size = ((long)(uint)Marshal.ReadInt32(entry, 64) << 32) | (uint)Marshal.ReadInt32(entry, 68);
            var path = Path.Combine(to, Marshal.PtrToStringUni(IntPtr.Add(entry, 72)));
            if (folder) { Directory.CreateDirectory(path); continue; }
            var medium = Get(data, "FileContents", at, TYMED.TYMED_ISTREAM);
            var stream = (IStream)Marshal.GetObjectForIUnknown(medium.unionmember);
            long written = 0;
            try {
                using (var file = File.Create(path)) {
                    while (true) {
                        stream.Read(buffer, buffer.Length, read);
                        var got = Marshal.ReadInt32(read);
                        if (got == 0) break;
                        file.Write(buffer, 0, got);
                        written += got;
                    }
                }
                Console.WriteLine("{0} {1} {2}", at, written == size ? "whole" : "short", written);
            } catch (COMException) {
                Console.WriteLine("{0} failed", at);
            } finally {
                Marshal.ReleaseComObject(stream);
                ReleaseStgMedium(ref medium);
            }
        }
        GlobalUnlock(list.unionmember);
        ReleaseStgMedium(ref list);
    }
}
'@
[Paste]::Run($env:FDASH_PATHS)
