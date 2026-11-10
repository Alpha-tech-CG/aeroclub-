package fr.academiepilotage.backend.user;

import java.util.List;
import org.springframework.security.core.GrantedAuthority;
import org.springframework.security.core.annotation.AuthenticationPrincipal;
import org.springframework.security.core.userdetails.UserDetails;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

/** Profil du compte connecté. Route protégée (nécessite un JWT valide). */
@RestController
@RequestMapping("/api/me")
public class UserController {

    public record Me(String username, List<String> roles) {}

    @GetMapping
    public Me me(@AuthenticationPrincipal UserDetails principal) {
        List<String> roles = principal.getAuthorities().stream()
                .map(GrantedAuthority::getAuthority)
                .toList();
        return new Me(principal.getUsername(), roles);
    }
}
