using System.IO;
using System.Text.Json;
using AirPlayReceiver.Models;

namespace AirPlayReceiver.Services;

public class SettingsService
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true
    };

    public string AppDataFolder { get; }
    public string SettingsFilePath { get; }
    public string DefaultEngineFolder { get; }

    public SettingsService()
    {
        AppDataFolder = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "AirPlayReceiver");
        SettingsFilePath = Path.Combine(AppDataFolder, "settings.json");
        DefaultEngineFolder = Path.Combine(AppDataFolder, "engine");
        Directory.CreateDirectory(AppDataFolder);
    }

    public AirPlaySettings Load()
    {
        try
        {
            if (File.Exists(SettingsFilePath))
            {
                var json = File.ReadAllText(SettingsFilePath);
                var loaded = JsonSerializer.Deserialize<AirPlaySettings>(json, JsonOptions);
                if (loaded != null)
                {
                    if (string.IsNullOrWhiteSpace(loaded.DeviceName))
                        loaded.DeviceName = $"{Environment.MachineName} TV";
                    return loaded;
                }
            }
        }
        catch
        {
            // Fall back to defaults on corrupted config
        }

        return new AirPlaySettings();
    }

    public void Save(AirPlaySettings settings)
    {
        try
        {
            Directory.CreateDirectory(AppDataFolder);
            var json = JsonSerializer.Serialize(settings, JsonOptions);
            File.WriteAllText(SettingsFilePath, json);
        }
        catch
        {
            // Ignore write errors
        }
    }
}
