package fr.academiepilotage.backend.updates;

import java.util.List;
import java.util.Optional;
import org.springframework.data.jpa.repository.JpaRepository;

public interface AssetVersionRepository extends JpaRepository<AssetVersion, Long> {

    /** Toutes les lignes plus récentes que le curseur du client, triées. */
    List<AssetVersion> findByVersionGreaterThanOrderByVersionAsc(long version);

    /** Dernière version connue (pour informer le client de la cible). */
    Optional<AssetVersion> findTopByOrderByVersionDesc();
}
