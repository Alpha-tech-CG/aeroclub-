package fr.academiepilotage.backend.updates;

import java.util.List;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

/**
 * Manifeste de mise à jour différentielle.
 *
 * <p>Le client appelle {@code GET /api/updates/manifest?sinceVersion=N} avec la
 * version qu'il possède ; il reçoit les assets modifiés depuis, plus la version
 * cible. Il ne télécharge donc que le delta.
 */
@RestController
@RequestMapping("/api/updates")
public class UpdateController {

    private final AssetVersionRepository repo;

    public UpdateController(AssetVersionRepository repo) {
        this.repo = repo;
    }

    public record ManifestEntry(
            String path,
            String assetType,
            long version,
            String sha256,
            Long sizeBytes,
            String url,
            boolean revoked) {}

    public record Manifest(long latestVersion, long sinceVersion, List<ManifestEntry> entries) {}

    @GetMapping("/manifest")
    public Manifest manifest(@RequestParam(defaultValue = "0") long sinceVersion) {
        List<ManifestEntry> entries = repo
                .findByVersionGreaterThanOrderByVersionAsc(sinceVersion)
                .stream()
                .map(a -> new ManifestEntry(
                        a.getPath(),
                        a.getAssetType(),
                        a.getVersion(),
                        a.getSha256(),
                        a.getSizeBytes(),
                        a.getUrl(),
                        a.isRevoked()))
                .toList();
        long latest = repo.findTopByOrderByVersionDesc()
                .map(AssetVersion::getVersion)
                .orElse(0L);
        return new Manifest(latest, sinceVersion, entries);
    }
}
