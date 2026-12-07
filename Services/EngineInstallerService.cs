using System.IO;
using System.IO.Compression;
using System.Net.Http;
using System.Text.Json;

namespace AirPlayReceiver.Services;

public class EngineInstallerService
{
    private readonly SettingsService _settingsService;
    private static readonly HttpClient Http = new()
    {
        Timeout = TimeSpan.FromMinutes(10)
    };

    static EngineInstallerService()
    {
        Http.DefaultRequestHeaders.UserAgent.ParseAdd("AirPlayReceiverWin11/1.0");
    }

    public EngineInstallerService(SettingsService settingsService)
    {
        _settingsService = settingsService;
    }

    /// <summary>
    /// Downloads a portable Windows UxPlay + GStreamer bundle from GitHub Releases
    /// and extracts it to %LocalAppData%\AirPlayReceiver\engine\.
    /// </summary>
    public async Task<string> DownloadAndInstallAsync(
        IProgress<(double Percent, string Status)> progress,
        CancellationToken cancellationToken = default)
    {
        progress.Report((2, "กำลังค้นหาเวอร์ชันล่าสุดของ UxPlay Engine..."));

        var downloadUrl = await ResolvePortableZipUrlAsync(cancellationToken);
        if (string.IsNullOrEmpty(downloadUrl))
            throw new InvalidOperationException("ไม่พบไฟล์ UxPlay Portable สำหรับ Windows x64 บน GitHub");

        var tempZip = Path.Combine(Path.GetTempPath(), $"uxplay-engine-{Guid.NewGuid():N}.zip");
        var targetDir = _settingsService.DefaultEngineFolder;

        try
        {
            progress.Report((5, "กำลังดาวน์โหลด AirPlay Engine (UxPlay + GStreamer)..."));

            using (var response = await Http.GetAsync(downloadUrl, HttpCompletionOption.ResponseHeadersRead, cancellationToken))
            {
                response.EnsureSuccessStatusCode();
                var totalBytes = response.Content.Headers.ContentLength ?? -1L;

                await using var contentStream = await response.Content.ReadAsStreamAsync(cancellationToken);
                await using var fileStream = new FileStream(tempZip, FileMode.Create, FileAccess.Write, FileShare.None, 81920, true);

                var buffer = new byte[81920];
                long totalRead = 0;
                int bytesRead;

                while ((bytesRead = await contentStream.ReadAsync(buffer, cancellationToken)) > 0)
                {
                    await fileStream.WriteAsync(buffer.AsMemory(0, bytesRead), cancellationToken);
                    totalRead += bytesRead;

                    if (totalBytes > 0)
                    {
                        var pct = 5.0 + (totalRead * 75.0 / totalBytes);
                        var mbRead = totalRead / (1024.0 * 1024.0);
                        var mbTotal = totalBytes / (1024.0 * 1024.0);
                        progress.Report((pct, $"กำลังดาวน์โหลด... {mbRead:F1} / {mbTotal:F1} MB"));
                    }
                    else
                    {
                        var mbRead = totalRead / (1024.0 * 1024.0);
                        progress.Report((40, $"กำลังดาวน์โหลด... {mbRead:F1} MB"));
                    }
                }
            }

            progress.Report((82, "กำลังแตกไฟล์ Engine ลงเครื่อง..."));

            if (Directory.Exists(targetDir))
            {
                try { Directory.Delete(targetDir, true); } catch { /* Best effort */ }
            }
            Directory.CreateDirectory(targetDir);

            await Task.Run(() => ZipFile.ExtractToDirectory(tempZip, targetDir, overwriteFiles: true), cancellationToken);

            var exePath = Directory.EnumerateFiles(targetDir, "uxplay.exe", SearchOption.AllDirectories)
                .FirstOrDefault();

            if (string.IsNullOrEmpty(exePath))
                throw new FileNotFoundException("แตกไฟล์สำเร็จแต่ไม่พบไฟล์ uxplay.exe ภายในแพ็กเกจ");

            progress.Report((100, "ติดตั้ง AirPlay Engine เรียบร้อยแล้ว!"));
            return exePath;
        }
        finally
        {
            if (File.Exists(tempZip))
            {
                try { File.Delete(tempZip); } catch { /* Ignore */ }
            }
        }
    }

    private static async Task<string?> ResolvePortableZipUrlAsync(CancellationToken ct)
    {
        // Repositories known to bundle the standalone CLI uxplay.exe + GStreamer runtime for Windows x64
        var repos = new[]
        {
            ("jorjanion/uxplay-desktop", "win-x64.zip")
        };

        foreach (var (repo, assetMatch) in repos)
        {
            try
            {
                var apiUrl = $"https://api.github.com/repos/{repo}/releases/latest";
                using var resp = await Http.GetAsync(apiUrl, ct);
                if (!resp.IsSuccessStatusCode) continue;

                await using var stream = await resp.Content.ReadAsStreamAsync(ct);
                using var doc = await JsonDocument.ParseAsync(stream, cancellationToken: ct);
                if (!doc.RootElement.TryGetProperty("assets", out var assets)) continue;

                foreach (var asset in assets.EnumerateArray())
                {
                    var name = asset.GetProperty("name").GetString() ?? string.Empty;
                    if (name.EndsWith(assetMatch, StringComparison.OrdinalIgnoreCase))
                    {
                        return asset.GetProperty("browser_download_url").GetString();
                    }
                }
            }
            catch
            {
                // Try next mirror repo
            }
        }

        return null;
    }
}
