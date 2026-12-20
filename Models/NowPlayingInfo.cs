namespace AirPlayReceiver.Models;

public sealed class NowPlayingInfo
{
    public string Title { get; init; } = string.Empty;
    public string Artist { get; init; } = string.Empty;
    public string Album { get; init; } = string.Empty;
    public byte[]? CoverArtBytes { get; init; }

    public bool HasAnyMetadata =>
        !string.IsNullOrWhiteSpace(Title) ||
        !string.IsNullOrWhiteSpace(Artist) ||
        !string.IsNullOrWhiteSpace(Album) ||
        (CoverArtBytes != null && CoverArtBytes.Length > 0);
}
